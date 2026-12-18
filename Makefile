bin: src/main.rs src/lib.rs Cargo.toml
	cargo build --release
	cp target/release/palavra-musica bin

# site em WebAssembly: gera web/palavra_musica.wasm (sirva a pasta web/)
web: web/palavra_musica.wasm

web/palavra_musica.wasm: src/lib.rs Cargo.toml
	cargo build --release --lib --target wasm32-unknown-unknown
	cp target/wasm32-unknown-unknown/release/palavra_musica.wasm web/

serve: web
	python3 -m http.server 8000 -d web
