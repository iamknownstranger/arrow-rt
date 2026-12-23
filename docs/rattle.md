# How Rattle verifies a program

Rattle combines a Rust-like systems language, AnTT for writing and checking
proofs, and a formal model of x86-64 Linux. The compiler lowers source to its
mid-level intermediate representation (MIR). It generates proof obligations
about that MIR, then AnTT checks the evidence for each obligation. The verified
backend has a refinement theorem connecting the verified MIR to the behavior of
the generated executable in the machine model. The compiler's front end is
trusted to translate the source and its contracts correctly.
[Compiler overview][rattle] · [Reference front end][reference-fe] · [Backend theorem][backend]

## Contracts and ownership

Rattle supports owned values, shared borrows and exclusive mutable borrows,
along with familiar structs, enums, traits and generics. Plain Rattle types are
linear by default. Implementing `Drop` permits discarding a value, and
implementing `Copy` permits duplication. The borrow checker tracks loans along
control-flow paths and generates evidence that the verifier checks. Unsafe
operations go through the verifier as well. Raw pointer code may require a
handwritten separation-logic proof.
[Language guide][guide] · [Language reference][reference] · [Handwritten proofs][by-hand]

A `requires` clause is a proposition that verified callers must establish.
It has no runtime check. An `ensures` clause describes successful return, so a
function with a postcondition alone may still panic or diverge.
`#[never_panics]` and `#[total]` express stronger claims. Totality includes
termination under the stated scheduling and resource assumptions. A shared
borrow is modeled as `x.now`. A mutable borrow exposes `x.old` at entry and
`x.new` at the end of the borrow. A type can attach an invariant with a ghost
field and use `Model` to present a simpler mathematical value to contracts.
Ghost fields and proof assertions are erased before execution.
[Contracts and invariants][guide] · [Contract semantics][statements]

Plain Rattle places proof obligations on indexing, integer overflow, shifts,
division and narrowing conversions. It omits runtime checks for those
operators. Plain floating-point arithmetic also requires evidence that its
result is free of NaN. `MaybeNan<f64>` supports IEEE arithmetic that may yield
NaN. The Rust dialect supports NaNs on ordinary floats, makes indexing and
ordinary integer overflow panic, and makes its types discardable. SIMD
floating-point lanes may contain NaN in either dialect. Proving Rust-dialect
code safe leaves its runtime checks in the language semantics. A claim about
emitted bounds checks needs inspection of the compiled loop.
[Operators, dialects, and SIMD][reference]

## What AnTT checks

AnTT is a predicative Cartesian cubical type theory. A proposition is a type
and its proof is a value of that type. It uses an Agda-like surface syntax,
including `≡` for paths of equality, `×` for products, and dependent
function types. Tactics such as `simp` and `omega` fill proof terms at a
specific expected type. The elaborator builds those terms and passes them to
the kernel for checking. A project can opt into axioms explicitly.
[AnTT overview][antt] · [AnTT primer][primer]

In a Rattle crate, `specs/Lib.antt` exports the vocabulary visible as
`specs` in contracts, and `lemmas/` supplies reusable theorems. The compiler
generates records of obligations as `Rattle.CRATE.crate.needs`. A handwritten
proof constructs a value of the appropriate record type, using the facts
available at each goal. Loop invariants and termination measures are supplied
through `proofs/Invariants.antt`; that module works with the compiler's
generated `given` types. Verifying standalone AnTT lemmas checks their
mathematical statements. Demonstrating that a Rattle function implements
those statements requires proof terms accepted against that function's
generated obligations in a verified Rattle build.
[Proof generation][guide] · [Generated obligations and invariants][reference]

## Toolchain and trusted base

The native toolchain uses Bazel and searches for `src/lib.rt` or
`src/main.rt`. AnTT can also check independent `.antt` modules. Its lexer
uses `--` for line comments, so this repository's checker stages a temporary
copy with the requested SPDX first line converted to AnTT syntax. The native
compiler requires x86-64 Linux with AVX2 for the documented upstream setup.
Cargo builds AnTT from a pinned Rust nightly. AnTT then runs a small
compiler written in AnTT to produce the first Rattle compiler. Subsequent
self-hosted stages culminate in two optimized builds compared byte for byte.
[Crate layout][reference] · [Native requirements][rattle] · [Bootstrap stages][bootstrap]

A Rattle verdict relies on the source-to-MIR translation, logic and library
contracts, AnTT and the build driver, and the x86 and Linux model. The
backend theorem concerns executions in that model. Resource exhaustion can
still abort execution. Foreign calls introduce their contracts as axioms and
change the scope of the guarantee. AnTT has separate fast and slow kernels.
Its upstream instructions describe using a fresh cache and
`antt-core --show` to recheck elaborated core terms and inspect the actual
theorem statements. A cold standalone check and a native verdict answer
different questions.
[Threat model][threat] · [AnTT trusted base and recheck][antt]

## What this means for arrow-rt

- **Airlock.** Parse IPC framing and FlatBuffers from bounded, immutable
  bytes. Check dimensions and extents before constructing borrowed typed
  views. The private descriptor in this repository has an inline pair of
  pointers and byte extents. The C Data Interface uses a pointer to a
  buffer-pointer array and includes additional fields and release ownership.
  IPC offsets refer to positions within a message body.
  [Arrow columnar and IPC format][arrow] · [Arrow C Data Interface][arrow-c]
- **Witness.** A successful validation should establish the physical byte
  span, LSB-first lookup at `offset + row`, and effective address alignment
  after applying the offset. The absent bitmap represents all-valid input
  when `null_count == 0`; Arrow also permits an explicit all-valid bitmap.
  Shared input borrows and an exclusive output borrow encode disjoint
  access in the kernel. A ghost invariant can tie these runtime facts to the
  mathematical model at every constructor.
  [Arrow validity bitmap][arrow] · [Rattle invariants][guide]
- **Kernels.** With IEEE Float64, an ordered sum and a lane-reassociated
  sum may yield different results. The current sum specifies logical row order.
  NaNs are unordered for the greater-than filter. Validity and comparison
  masks both map lane zero to the first output bit. Portable `Simd` expresses
  lane operations; actual AVX2 and AVX-512 paths require the corresponding
  machine code and supported processor configurations. The `Aligned64` tag
  establishes an address property only. Rattle supplies verified
  `asm fn` for processor-specific code, while its documented language
  excludes `core::arch` and ordinary `asm!`.
  [SIMD and processor rules][reference] · [Assembly verification][asm]
- **Transport.** The Rust bridge serializes a standard Arrow stream and seals
  its Linux memfd. It can send the descriptor over a Unix datagram or give it
  to a child process as stdin. A Rattle child can consume inherited stdin using
  modeled reads. The upstream socket wrappers omit ancillary data, which is
  where Linux carries `SCM_RIGHTS` descriptors. The airlock itself starts with
  a borrowed byte slice. Rattle exposes `memfd_create` for supported flags,
  while its standard library lacks an `mmap` interface. The underlying model
  excludes `MFD_HUGETLB` and successful `MAP_HUGETLB`. The arena's
  caller-supplied backing establishes virtual-address alignment and ownership.
  [Socket implementation][messages] · [Linux wrappers][linux-api] · [Linux model coverage][linux-model]

[rattle]: https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/README.md
[guide]: https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/docs/GUIDE.md
[reference]: https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/docs/REFERENCE.md
[reference-fe]: https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/reference/README.md
[backend]: https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/compiler/backend/refinement/README.md
[statements]: https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/compiler/proving/statements/README.md
[by-hand]: https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/docs/BY_HAND.md
[antt]: https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/antt/README.md
[primer]: https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/antt/docs/primer.md
[bootstrap]: https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/bootstrap/README.md
[threat]: https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/docs/THREAT_MODEL.md
[asm]: https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/logic/assembly/README.md
[messages]: https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/library/std/src/io/messages.rt
[linux-api]: https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/library/std/src/os/linux.rt
[linux-model]: https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/x86-model/x86-user/docs/COVERAGE.md
[arrow]: https://arrow.apache.org/docs/format/Columnar.html
[arrow-c]: https://arrow.apache.org/docs/format/CDataInterface.html
