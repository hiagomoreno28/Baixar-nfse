# Baixar NFS-e

Programa de Windows, em Rust, para baixar NFS-e do Portal Nacional, guardar o XML e o PDF por empresa e competência e conferir as notas.

**Situação:** o programa está completo, das telas à conferência com o Domínio, mas ainda sem teste com empresa real. Falta o DANFSe Especial, para operações sem ISSQN.

## Rodar

É preciso ter o [Rust](https://rustup.rs) instalado no Windows.

```
cargo run
cargo run --example demonstracao
cargo test
cargo build --release
```

O executável sai em `target\release\baixar-nfse.exe`. Em cada PR, o GitHub Actions também o gera, no fim da página da execução.

Para gerar o instalador, com o [Inno Setup 6](https://jrsoftware.org/isinfo.php), rode `iscc instalador\notas-de-servico.iss` depois do `cargo build --release`. Ele sai em `target\instalador`, instala sem pedir administrador e cria os atalhos na área de trabalho e no menu Iniciar. O GitHub Actions também o gera.

A demonstração abre as mesmas telas com empresas fictícias, sem certificado nem Portal.

## Onde está cada coisa

| Caminho | Conteúdo |
| --- | --- |
| `CLAUDE.md` | Por onde continuar e regras do projeto |
| `docs/ESPECIFICACAO.md` | O que o programa faz e as decisões tomadas |
| `docs/REFERENCIA.md` | Campos do XML, resposta da API e regras vindas da automação em Python |
| `docs/telas/` | Imagens das dez telas |
| `src/` | Código, com um módulo por responsabilidade |
| `instalador/` | Instalador do Windows, com o atalho na área de trabalho |
| `icone/` | Ícone do programa |
| `tests/aceitacao.rs` | O que cada etapa precisa cumprir |
| `tests/telas.rs` | Percorre as telas clicando, com Windows e Portal de mentira |
| `examples/demonstracao.rs` | Demonstração. Com `TELAS=pasta`, grava uma imagem de cada tela |
| `tests/windows.rs` | Teste do certificado e da conexão, com um Portal local. Roda no GitHub Actions |

## Dados de cliente

O repositório é público. Certificado, senha, nota real, nome e CNPJ de cliente nunca entram aqui. Os exemplos usam empresas fictícias.
