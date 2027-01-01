py := "uv run --project crates/sim-py --no-sync"

# List the commands
default:
    @just --list

# Install web and Python dependencies
setup:
    cd web && npm install
    uv sync --project crates/sim-py --no-install-project --inexact

# Everything: lint, cargo, pytest and browser tests, side by side
[parallel]
test: test-rust test-py test-web

test-rust:
    cargo fmt --all --check
    cargo clippy --workspace --all-targets --locked -- -D warnings
    cargo test --workspace --locked

test-py: setup
    {{py}} maturin develop --release --uv --manifest-path crates/sim-py/Cargo.toml
    {{py}} pytest crates/sim-py/tests eval train

test-web: setup
    cd web && npm run build && npm test

# Score the rule-based driver on the 100 test tracks
eval: setup
    {{py}} maturin develop --release --uv --manifest-path crates/sim-py/Cargo.toml
    {{py}} python eval/evaluate.py

# Train for any track with three seeds side by side, 5 to 10 minutes. Results go to runs/
train: setup
    uv sync --project crates/sim-py --no-install-project --inexact --group train
    {{py}} maturin develop --release --uv --manifest-path crates/sim-py/Cargo.toml
    for seed in 0 1 2; do RAYON_NUM_THREADS=1 {{py}} python train/ppo.py any $seed & done; wait

# Teach the driver for any track to race in a pack, three seeds, about 20 minutes
train-pack: setup
    uv sync --project crates/sim-py --no-install-project --inexact --group train
    {{py}} maturin develop --release --uv --manifest-path crates/sim-py/Cargo.toml
    for seed in 0 1 2; do RAYON_NUM_THREADS=1 {{py}} python train/pack.py $seed & done; wait

# Web page with live reload; open the network address on a phone or tablet
dev: setup
    cd web && npm run wasm && npm run dev

# Copy the current source to versions/<id>, where it stays playable
freeze:
    node scripts/freeze.mjs

# Build the whole GitHub Pages site into dist/
site:
    node scripts/build-site.mjs

# Record the lap and track fixtures again after a deliberate change to the simulation
record:
    cargo run --release -p apex-sim --example record_lap > target/lap.json
    cargo run --release -p apex-sim --example record_tracks > target/tracks.json
    mv target/lap.json target/tracks.json fixtures/
