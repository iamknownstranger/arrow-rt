// SPDX-License-Identifier: Apache-2.0
//! Linux transport for sealed Arrow IPC streams over Unix datagrams or child stdin.

use std::{
    fs::File,
    io::{self, BufReader, IoSlice, IoSliceMut, Read, Seek},
    mem::MaybeUninit,
    os::{
        fd::AsFd,
        unix::{fs::FileExt, net::UnixDatagram},
    },
    process::{Child, Command, Stdio},
};

use arrow_array::RecordBatch;
use arrow_schema::{ArrowError, Schema};
use rustix::{
    fs::{MemfdFlags, SealFlags, fcntl_add_seals, fcntl_get_seals, memfd_create},
    net::{
        RecvAncillaryBuffer, RecvAncillaryMessage, RecvFlags, ReturnFlags, SendAncillaryBuffer,
        SendAncillaryMessage, SendFlags, recvmsg, sendmsg,
    },
};

use crate::{read_stream, write_stream};

const STREAM_TAG: u8 = 1;
const REQUIRED_SEALS: SealFlags = SealFlags::WRITE
    .union(SealFlags::SHRINK)
    .union(SealFlags::GROW)
    .union(SealFlags::SEAL);

fn sealed_stream(schema: &Schema, batches: &[RecordBatch]) -> Result<File, ArrowError> {
    let mut file = File::from(
        memfd_create(c"arrow-rt", MemfdFlags::CLOEXEC | MemfdFlags::ALLOW_SEALING)
            .map_err(io::Error::from)?,
    );
    write_stream(&mut file, schema, batches)?;
    fcntl_add_seals(&file, REQUIRED_SEALS).map_err(io::Error::from)?;
    file.rewind()?;
    Ok(file)
}

/// Start a runtime that reads the sealed IPC memfd on standard input.
pub fn spawn_with_stream(
    command: &mut Command,
    schema: &Schema,
    batches: &[RecordBatch],
) -> Result<Child, ArrowError> {
    let input = sealed_stream(schema, batches)?;
    Ok(command.stdin(Stdio::from(input)).spawn()?)
}

/// Send one sealed memfd to a connected Unix datagram peer using SCM_RIGHTS.
pub fn send_stream(
    socket: &UnixDatagram,
    schema: &Schema,
    batches: &[RecordBatch],
) -> Result<(), ArrowError> {
    let file = sealed_stream(schema, batches)?;
    let fds = [file.as_fd()];
    let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(1))];
    let mut control = SendAncillaryBuffer::new(&mut space);
    if !control.push(SendAncillaryMessage::ScmRights(&fds)) {
        return Err(io::Error::other("failed to encode the memfd descriptor").into());
    }

    let bytes = sendmsg(
        socket,
        &[IoSlice::new(&[STREAM_TAG])],
        &mut control,
        SendFlags::empty(),
    )
    .map_err(io::Error::from)?;
    if bytes != 1 {
        return Err(io::Error::new(io::ErrorKind::WriteZero, "short memfd notification").into());
    }
    Ok(())
}

/// Receive a sealed stream whose file size is at most `max_stream_bytes`.
pub fn receive_stream(
    socket: &UnixDatagram,
    max_stream_bytes: u64,
) -> Result<Vec<RecordBatch>, ArrowError> {
    let mut tag = [0];
    let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(1))];
    let mut control = RecvAncillaryBuffer::new(&mut space);
    let message = recvmsg(
        socket,
        &mut [IoSliceMut::new(&mut tag)],
        &mut control,
        RecvFlags::CMSG_CLOEXEC,
    )
    .map_err(io::Error::from)?;
    if message.bytes != 1
        || tag[0] != STREAM_TAG
        || message
            .flags
            .intersects(ReturnFlags::TRUNC | ReturnFlags::CTRUNC)
    {
        return Err(invalid_data("invalid memfd notification").into());
    }

    let mut file = None;
    for item in control.drain() {
        let RecvAncillaryMessage::ScmRights(fds) = item else {
            return Err(invalid_data("unexpected ancillary message").into());
        };
        for fd in fds {
            if file.is_some() {
                return Err(invalid_data("expected one memfd descriptor").into());
            }
            file = Some(File::from(fd));
        }
    }
    let file = file.ok_or_else(|| invalid_data("missing memfd descriptor"))?;
    if !fcntl_get_seals(&file)
        .map_err(io::Error::from)?
        .contains(REQUIRED_SEALS)
    {
        return Err(invalid_data("IPC stream memfd is not sealed").into());
    }
    if file.metadata()?.len() > max_stream_bytes {
        return Err(invalid_data("IPC stream exceeds the configured byte limit").into());
    }

    read_stream(BufReader::new(PositionedReader { file, offset: 0 }))
}

fn invalid_data(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

struct PositionedReader {
    file: File,
    offset: u64,
}

impl Read for PositionedReader {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        // SCM_RIGHTS duplicates an open file description, including its shared seek offset.
        let bytes = self.file.read_at(buffer, self.offset)?;
        self.offset += bytes as u64;
        Ok(bytes)
    }
}
