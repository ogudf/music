# music

CLI em Rust que transforma uma palavra em uma seed e a seed em uma música instrumental em MP3.

A mesma palavra sempre gera a mesma música. Não há voz nem letra: só melodia, acordes, baixo, arpejo e bateria suave, tudo sintetizado no código.

## Build

Precisa de Rust e de um compilador C (o encoder LAME é compilado junto).

```bash
make        # compila e deixa o executável em ./bin
```

## Uso

```bash
./bin oceano                  # gera out/oceano.mp3
./bin                         # pergunta a palavra
./bin sol -o sol.mp3 -b 16    # arquivo e número de compassos (padrão 32)
```

O terminal mostra a seed, o tom, o modo e o andamento.

## Como funciona

- A palavra (sem diferenciar maiúsculas) passa por FNV-1a de 64 bits e vira a seed.
- A seed define tom, modo (maior, menor, dórico, mixolídio, lídio), andamento (72 a 120 bpm) e uma progressão de acordes clássica.
- A melodia anda por graus próximos da escala, pousa em notas do acorde nos tempos fortes, repete frases (A A B A) e termina na tônica.
- Síntese própria (lead, pad, baixo, pluck, bateria), reverb e fade-out; codificação MP3 com LAME a 192 kbps.

## Site (WebAssembly)

```bash
make serve    # compila o .wasm e serve web/ em http://localhost:8000
```

Digite a palavra e a música é gerada no próprio navegador (o núcleo em `src/lib.rs` compilado para `wasm32-unknown-unknown`, sem JS de síntese). A página toca o áudio, mostra a forma de onda, a ficha da música (tom, andamento, timbres, seed), a frase da melodia e baixa em WAV. O MP3 continua só na CLI.
