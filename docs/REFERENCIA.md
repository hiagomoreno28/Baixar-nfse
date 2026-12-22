# Referência técnica

Regras tiradas da automação em Python que já baixa e confere as notas. Os nomes de campo devem ser conferidos com o leiaute oficial e com XMLs reais.

## Consulta

| Ambiente | Endereço |
| --- | --- |
| Produção | `https://adn.nfse.gov.br` |
| Produção restrita (testes) | `https://adn.producaorestrita.nfse.gov.br` |

`GET {endereço}/contribuintes/DFe/{NSU}?lote=true&cnpjConsulta={CNPJ}`, com `Accept: application/json` e o certificado na conexão.

- A primeira consulta usa NSU 1. As seguintes usam o último NSU gravado mais 1.
- A automação espera 1,5 segundo entre chamadas.
- 429 ou 5xx: respeitar `Retry-After`. Sem ele, esperar 10 s, 20 s, 30 s e assim por diante, até 6 tentativas.
- 404 ou lote vazio: não há documento novo.

Resposta em JSON. A API já variou entre `PascalCase` e `camelCase`, então aceite os dois:

| Campo | Conteúdo |
| --- | --- |
| `StatusProcessamento` | Situação da consulta |
| `LoteDFe` | Lista de documentos |
| `LoteDFe[].NSU` | Número sequencial |
| `LoteDFe[].ChaveAcesso` | Chave da nota |
| `LoteDFe[].TipoDocumento` | Contém `EVENTO` quando é evento |
| `LoteDFe[].TipoEvento` | Tipo do evento |
| `LoteDFe[].ArquivoXml` | XML em base64, normalmente com gzip |
| `Erros`, `Alertas` | Códigos como E2220 |

## XML da nota

Ignore o namespace e procure pelo nome local.

| Dado | Onde fica |
| --- | --- |
| Chave | Atributo `Id` de `infNFSe`, sem o prefixo `NFS` |
| Número | `infNFSe/nNFSe` |
| Emissão | `infDPS/dhEmi` |
| Competência | `infDPS/dCompet` |
| Prestador | `infNFSe/emit` (`CNPJ` ou `CPF`, `xNome`); na falta, `infDPS/prest` |
| Tomador | `infDPS/toma` |
| Intermediário | `infDPS/interm` |
| Descrição | `infDPS/xDescServ` e `xInfComp` |
| Valor do serviço | `vServ`, dentro de `infDPS/valores` |
| Base, alíquota e ISS | `infNFSe/valores`: `vBC`, `pAliqAplic`, `vISSQN` |
| Retenção do ISS | `tribMun/tpRetISSQN`: 1 não retido, 2 pelo tomador, 3 pelo intermediário |
| Retenções federais | `tribFed`: `vRetIRRF`, `vRetCP`, `vRetCSLL`; `tribFed/piscofins`: `vPis`, `vCofins`, `tpRetPisCofins` |
| Totais | `infNFSe/valores`: `vTotalRet`, `vLiq` |

`valores` existe em `infNFSe` e em `infDPS`. São grupos diferentes.

## Eventos

A chave da nota está em `chNFSe`. `e101101` é cancelamento e `e105102` é substituição.

## Conferência com o Domínio

- O relatório é o Acompanhamento de Entradas. A automação lê `.xlsx` e `.csv` (UTF-8 ou Windows-1252, separado por `;` ou `,`). O `.xls` antigo precisa ser convertido.
- A linha de cabeçalho está entre as 40 primeiras. Procure as colunas por nome aproximado: número, valor e data. Ignore linhas sem número ou com valor zero.
- Considere só as notas de serviço: espécie 39 ou CFOP 1933 e 2933.
- Compare o número sem zeros à esquerda. Se não achar e o número tiver 11 dígitos ou mais no formato ano mais sequencial, compare só o sequencial.
- Alguns prestadores emitem com `vServ` zerado e escrevem o valor na descrição. Nesse caso, use o maior valor monetário do texto e avise.
