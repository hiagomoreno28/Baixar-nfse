# Baixar NFS-e

Programa de Windows, em Rust, para baixar NFS-e do Portal Nacional, guardar o XML e o PDF por empresa e competência e conferir as notas.

**Situação:** as etapas 1 e 2 estão prontas (certificado, consulta ao Portal e gravação dos XMLs nas pastas), ainda sem teste com empresa real. Faltam o PDF, as telas e a conferência com o Domínio.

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
| `tests/windows.rs` | Teste do certificado e da conexão, com um Portal local. Roda no GitHub Actions |

## Dados de cliente

O repositório é público. Certificado, senha, nota real, nome e CNPJ de cliente nunca entram aqui. Os exemplos usam empresas fictícias.
