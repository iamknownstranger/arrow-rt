# SPDX-License-Identifier: Apache-2.0
FROM ubuntu:26.04@sha256:59ece4bf6b7ecc5850550e13c2703fd252715fa4b0108bddb402651f68274c4c

SHELL ["/bin/bash", "-euo", "pipefail", "-c"]
ENV CARGO_HOME=/opt/cargo RUSTUP_HOME=/opt/rustup RATTLE_ROOT=/opt/rattle
ENV PATH=/opt/cargo/bin:/usr/local/bin:$PATH
ENV ARROW_TESTING_DIR=/tmp/arrow-testing CARGO_TARGET_DIR=/tmp/arrow-rt-target

RUN apt-get update \
    && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends build-essential ca-certificates curl git python3 zstd \
    && rm -rf /var/lib/apt/lists/*

RUN curl --fail --silent --show-error --location --retry 3 \
        https://static.rust-lang.org/rustup/archive/1.28.2/x86_64-unknown-linux-gnu/rustup-init \
        --output /tmp/rustup-init \
    && echo '20a06e644b0d9bd2fbdbfd52d42540bdde820ea7df86e92e533c073da0cdd43c  /tmp/rustup-init' | sha256sum --check \
    && chmod +x /tmp/rustup-init \
    && /tmp/rustup-init -y --no-modify-path --profile minimal --default-toolchain 1.96.0 \
    && rm /tmp/rustup-init

RUN curl --fail --silent --show-error --location --retry 3 \
        https://github.com/bazelbuild/bazelisk/releases/download/v1.31.0/bazelisk-linux-amd64 \
        --output /usr/local/bin/bazel \
    && echo '37c6c243a5a0d2cb6a16a74012c108c47ae9eb5c0455251881e66e7f393a4ce1  /usr/local/bin/bazel' | sha256sum --check \
    && chmod +x /usr/local/bin/bazel

RUN git init "$RATTLE_ROOT" \
    && git -C "$RATTLE_ROOT" fetch --depth=1 https://github.com/anthropics/rattle.git 3237c1496bb7566637d2bacf51c67d8c984d4e56 \
    && git -C "$RATTLE_ROOT" checkout --detach FETCH_HEAD

RUN mkdir "$RATTLE_ROOT/rattle/build" \
    && curl --fail --silent --show-error --location --retry 3 --retry-all-errors --connect-timeout 15 --max-time 300 \
        https://github.com/CS21B043/rattle-bench/releases/download/rattle-3237c1496/rattle-3237c1496-x86_64-linux.tar.zst \
        --output /tmp/rattle.tar.zst \
    && echo '05c736b843a8db2713e532f3c047bb35ba4d3f7d05e24341dc5c36dc4b74af8d  /tmp/rattle.tar.zst' | sha256sum --check \
    && tar -xOf /tmp/rattle.tar.zst rattle-3237c1496-x86_64-linux/rattle > "$RATTLE_ROOT/rattle/build/rattle" \
    && echo "f33002fbf311d44a0c1d4df229dbcbed5bdb06e401a992fb12f615fdc35747e0  $RATTLE_ROOT/rattle/build/rattle" | sha256sum --check \
    && chmod +x "$RATTLE_ROOT/rattle/build/rattle" \
    && rm /tmp/rattle.tar.zst

WORKDIR /workspace
