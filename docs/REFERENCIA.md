# Referência técnica

Regras tiradas da automação em Python que já baixa e confere as notas. Os nomes de campo devem ser conferidos com o leiaute oficial e com XMLs reais.

## Consulta

| Ambiente | Endereço |
| --- | --- |
| Produção | `https://adn.nfse.gov.br` |
| Produção restrita (testes) | `https://adn.producaorestrita.nfse.gov.br` |

`GET {endereço}/contribuintes/DFe/{NSU}?lote=true&cnpjConsulta={CNPJ}`, com `Accept: application/json` e o certificado na conexão. `cnpjConsulta` é o CNPJ inteiro: na consulta da matriz, as notas das filiais não vêm. O certificado serve para qualquer CNPJ com os mesmos 8 primeiros números (sem isso, E2243), e a filial sem nota responde E2220.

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
| Prestador | `infNFSe/emit` (`CNPJ` ou `CPF`, `xNome`); na falta, ou com `tpEmit` 2 ou 3, `infDPS/prest` |
| Tomador | `infDPS/toma` |
| Intermediário | `infDPS/interm` |
| Descrição | `infDPS/xDescServ` e `xInfComp` |
| Valor do serviço | `vServ`, dentro de `infDPS/valores` |
| Base, alíquota e ISS | `infNFSe/valores`: `vBC`, `pAliqAplic`, `vISSQN` |
| Retenção do ISS | `tribMun/tpRetISSQN`: 1 não retido, 2 pelo tomador, 3 pelo intermediário |
| Retenções federais | `tribFed`: `vRetIRRF`, `vRetCP`, `vRetCSLL`; `tribFed/piscofins`: `vPis`, `vCofins`, `tpRetPisCofins` |
| Totais | `infNFSe/valores`: `vTotalRet`, `vLiq` |

`valores` existe em `infNFSe` e em `infDPS`. São grupos diferentes.

## Versões do leiaute

A 1.02 mudou nomes em relação à 1.01, e o PDF aceita as duas:

| Dado | Até a 1.01 | A partir da 1.02 |
| --- | --- | --- |
| Dedução ou ajuste do ISS | `vDedRed/vDR`, `vCalcDR` | `vAjusteBC/vAjusteBCISSQN`, `vCalcAjusteBCISSQN` |
| Ajuste do IBS/CBS | `vCalcReeRepRes` | `vCalcAjusteBCIBSCBS` |
| Finalidade e destinatário | Dentro de `infDPS/IBSCBS` | Direto em `infDPS` |
| CST e classificação | `IBSCBS/valores/trib/gIBSCBS` | `IBSCBS/valores/trib` |

As descrições dos códigos e os municípios em `src/danfse/` vieram dos anexos publicados em [gov.br/nfse](https://www.gov.br/nfse/pt-br/biblioteca/documentacao-tecnica/documentacao-atual).

## Eventos

A chave da nota está em `chNFSe`. `e101101` é cancelamento e `e105102` é substituição. O programa também trata como cancelamento `e105104` (deferido por análise fiscal) e `e305101` (por ofício), como no Anexo II do leiaute oficial. Os outros eventos ficam guardados e não mudam a situação da nota.

## Pasta de controle

Fica em `_controle\{CNPJ}`, dentro da pasta principal.

| Item | Conteúdo |
| --- | --- |
| `controle.json` | Último NSU, filiais que já vieram na consulta, hora da última consulta sem novidade, situação e nome de cada nota, e o que falta organizar |
| `notas\{competência}\{chave}.xml` | XML original de toda nota baixada, qualquer que seja a escolha de arquivos |
| `eventos\{NSU}.xml` | Cancelamentos, substituições e outros eventos |
| `nao-lidos\{NSU}.xml` | Documentos que o programa não entendeu |
| `conferidas\{chave}` | Arquivo vazio para cada nota marcada como conferida |
| `pdfs\{chave}.pdf` | Cópia para abrir, quando a pessoa salvou só o XML |
| `trava` | Presa pelo sistema enquanto alguém baixa a empresa |

O download guarda tudo aqui, avança o NSU e só depois leva as notas para a pasta da empresa. Se cair no meio, a próxima execução termina.

## Conferência com o Domínio

- O relatório é o Acompanhamento de Entradas. A automação lê `.xlsx` e `.csv` (UTF-8 ou Windows-1252, separado por `;` ou `,`). Aqui, o programa também lê o `.xls`.
- A linha de cabeçalho está entre as 40 primeiras. Procure as colunas por nome aproximado: número, valor e data. Ignore linhas sem número ou com valor zero.
- Considere só as notas de serviço: espécie 39 ou CFOP 1933 e 2933.
- Compare o número sem zeros à esquerda. Se não achar e o número tiver 11 dígitos ou mais no formato ano mais sequencial, compare só o sequencial.
- Alguns prestadores emitem com `vServ` zerado e escrevem o valor na descrição. Nesse caso, use o maior valor monetário do texto e avise.
- Como o relatório não traz CNPJ, junta pelo número com o nome parecido do prestador. Se o nome não bater, pelo número com o valor. O nome pode vir cortado ou sem o LTDA.
- Nota cancelada e não lançada confere.
