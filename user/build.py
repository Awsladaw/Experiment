import os
import subprocess
from pathlib import Path

BASE_ADDRESS = 0x80400000
APP_SIZE_LIMIT = 0x20000

template = Path("src/linker.ld").read_text(encoding="utf-8")
original = f"BASE_ADDRESS = {BASE_ADDRESS:#x};"
if original not in template:
    raise SystemExit("Cannot find BASE_ADDRESS in src/linker.ld")

linker_dir = Path("target/app-linker").resolve()
linker_dir.mkdir(parents=True, exist_ok=True)

for app_id, source in enumerate(sorted(Path("src/bin").glob("*.rs"))):
    name = source.stem
    address = BASE_ADDRESS + app_id * APP_SIZE_LIMIT
    script = linker_dir / f"{name}.ld"
    script.write_text(
        template.replace(original, f"BASE_ADDRESS = {address:#x};", 1),
        encoding="utf-8",
    )

    env = os.environ.copy()
    env["CARGO_ENCODED_RUSTFLAGS"] = f"-C\x1flink-arg=-T{script}"
    subprocess.run(["cargo", "build", "--release", "--bin", name],
                   env=env, check=True)
    print(f"[build.py] {name} links at {address:#x}", flush=True)
