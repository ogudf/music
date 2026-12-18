bin: src/main.rs Cargo.toml
	cargo build --release
	cp target/release/palavra-musica bin
