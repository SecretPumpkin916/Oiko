build +FLAGS="":
    cargo build {{FLAGS}}

run +FLAGS="":
    cargo run {{FLAGS}}
ipfsopen:
    ipfs init
    ipfs daemon
test:
    cargo test
coverage:
    cargo llvm-cov --branch --html --open
