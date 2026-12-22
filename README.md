# Baixar NFS-e

Programa de Windows, em Rust, para baixar NFS-e do Portal Nacional, guardar o XML e o PDF por empresa e competência e conferir as notas.

**Situação:** esqueleto. A janela abre com o menu, mas as funções ainda não foram implementadas.

## Rodar

É preciso ter o [Rust](https://rustup.rs) instalado no Windows.

```
cargo run
cargo test
cargo build --release
```

O executável sai em `target\release\baixar-nfse.exe`.

## Onde está cada coisa

| Caminho | Conteúdo |
| --- | --- |
| `CLAUDE.md` | Por onde continuar e regras do projeto |
| `docs/ESPECIFICACAO.md` | O que o programa faz e as decisões tomadas |
| `docs/REFERENCIA.md` | Campos do XML, resposta da API e regras vindas da automação em Python |
| `docs/telas/` | Imagens das dez telas |
| `src/` | Código, com um módulo por responsabilidade |
| `tests/aceitacao.rs` | Testes que cada etapa precisa fazer passar |

## Dados de cliente

O repositório é público. Certificado, senha, nota real, nome e CNPJ de cliente nunca entram aqui. Os exemplos usam empresas fictícias.
