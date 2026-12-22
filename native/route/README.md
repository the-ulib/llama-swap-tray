# Optional request reader

The coordinator can use an opt-in Rust extension to read the top-level model
without building a Python object tree for every image URL or message. Its
normal install uses the standard Python JSON decoder. Both paths keep the
existing admission checks and forward the cached request bytes unchanged.

In the same environment as the proxy, with Rust and Python 3.10+ available,
run these commands from the repository root.

```powershell
python -m pip install ./native/route
$env:MODELVAULT_NATIVE = "1"
python -c "from modelvault_tray_route import model_v1; assert model_v1(b'{}') is None"
python -m unittest coordination.test_coordination
cargo test --manifest-path native/route/Cargo.toml --release --locked
```

The optional package builds with maturin and PyO3. Set `MODELVAULT_NATIVE=1`
in the coordinator process environment before it starts. A PowerShell variable
only applies to that session and its children. A separately scheduled task
has its own environment. Omit the variable to disable the reader. If the
extension cannot be imported, the coordinator logs a warning and uses Python.

For UTF-8 inference requests the reader validates the complete JSON document,
borrowing unescaped strings and returning only the top-level model. Inputs
of at least 2 MiB run on a worker thread. Duplicate keys for the model,
escaped top-level keys or model names, non-string models, other encodings and
unsupported JSON fall back to the original parser. The extension has no
network, admission or GPU responsibilities.
