# Instruções para continuar o projeto

Responda e escreva em português, inclusive nomes de funções, comentários e mensagens de commit.

Leia `docs/ESPECIFICACAO.md` e `docs/REFERENCIA.md` antes de programar, e olhe as imagens em `docs/telas/`. As etapas 1 a 3 estão feitas, e o que falta está marcado com `todo!()`.

## Regras

- O repositório é público. Nunca grave aqui certificado, senha, XML ou PDF real, nome ou CNPJ de cliente. Teste com nota real só fora desta pasta.
- Nomes de arquivo `.pfx` podem conter a senha. Não os mostre em log, mensagem de erro ou commit.
- A senha do certificado só existe na memória durante a importação.
- O certificado vem do repositório do Windows (usuário atual). Não extraia a chave privada.
- O programa não calcula imposto. A única conta é separar CSLL, PIS e Cofins quando o XML traz a soma, e a tela avisa que separou.
- Uma empresa por vez. O NSU só avança depois que os XMLs do lote estão gravados.
- Não use a API que gerava o DANFSe: foi suspensa em 03/08/2026.
- Itens em "Sugerido, falta confirmar" e "Em aberto" da especificação dependem da resposta do dono do projeto.

## Ordem

Ao terminar uma etapa, tire o `#[ignore]` dos testes dela em `tests/aceitacao.rs`.

1. **Consulta:** `certificado.rs` e `portal.rs`. O caminho sugerido é WinHTTP, da crate `windows`, com `WINHTTP_OPTION_CLIENT_CERT_CONTEXT`, porque usa o certificado do Windows sem exportar a chave. Janela de escolha: `CryptUIDlgSelectCertificateFromStore`. Importação: `PFXImportCertStore` sem `CRYPT_EXPORTABLE`.
2. **Pastas:** `xml.rs`, `pastas.rs`, `controle.rs` e `baixador.rs`.
3. **PDF:** `danfse.rs`, pelo Anexo I da Nota Técnica 008, versão 1.03.01, com a biblioteca `krilla`. Falta o DANFSe Especial (Anexo II), para operações do item 99. Para ver o resultado: `PDF_DE_TESTE=pasta cargo test --lib danfse`.
4. **Telas:** `telas/`, seguindo `docs/telas/`. Download em outra thread, para a janela não travar.
5. **Conferência:** `retencoes.rs` e `dominio.rs`.
6. **Teste com uma empresa real**, no computador do usuário.

## Antes de cada commit

```
cargo fmt
cargo clippy --all-targets
cargo test
git status
```

Confira no `git status` se nenhum arquivo de cliente entrou.
