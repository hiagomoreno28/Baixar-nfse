# Especificação do aplicativo de baixar NFS-e

Versão de 22/12/2026.

## O que o aplicativo faz

É um programa de Windows para o pessoal do fiscal baixar as NFS-e de uma empresa por vez, prestadas e tomadas, direto do Portal Nacional. Ele salva o XML e gera o PDF de cada nota, já na pasta da empresa e do mês.

Hoje isso é feito por um .bat que pede a senha do certificado A1 e baixa os XMLs. O aplicativo aproveita essa lógica e troca a linha de comando por telas.

As imagens das telas estão em [docs/telas](telas).

## Decisões

**Definido**

- A pessoa escolhe uma pasta principal, e o programa cria as pastas de empresa e de competência conforme a necessidade.
- O PDF é gerado pelo próprio programa, a partir do XML.
- Há uma área para importar certificados .pfx avulsos.
- Ao selecionar a empresa, abre a lista de certificados, em ordem alfabética e com busca por nome ou CNPJ. No começo era a janela do Windows, como no site da Receita Federal, mas ela não deixa escolher a ordem.
- Uma empresa por vez.
- O aplicativo é genérico: várias pessoas podem usar, cada uma no seu computador. Cada pessoa cadastra a própria pasta principal, e a escolha fica salva naquele computador.
- A pessoa escolhe baixar XML e PDF, XML ou PDF. O PDF serve para ela conferir a nota.
- O programa tem telas para ver os PDFs e fazer a conferência.
- O programa compara as notas tomadas com o relatório de entradas do Domínio, em uma tela própria.
- O visual segue as imagens em docs/telas, e a versão escura é a pré-definida.
- A tela Notas baixadas mostra CSLL, PIS e Cofins retidos separados, ao lado do PDF.
- Na tela Baixar notas, os botões de arquivo se chamam “XML e PDF”, “XML” e “PDF”.
- O aplicativo é nativo, escrito em Rust. A automação atual, em Python, serve só de referência para a lógica.
- O código fica em um repositório público. Certificado, senha, nota real, nome e CNPJ de cliente nunca entram nele; os testes usam dados fictícios.

**Sugerido, falta confirmar**

- Guardar a configuração para não perguntar sempre.
- Instalar no Windows o .pfx importado e usar o certificado de lá, sem pedir a senha de novo.
- Separar Prestadas e Tomadas em subpastas dentro do mês.
- Se algum dia for preciso guardar senha, usar só o Gerenciador de Credenciais do Windows.
- Marcar cada nota como conferida.
- Permitir a troca para a versão clara em Ajustes, com a escolha salva no computador da pessoa.
- Quando o XML trouxer CSLL, PIS e Cofins somados, separar pelas alíquotas e avisar na tela.

**Em aberto**

- [ ] Os certificados já estão instalados no Windows das máquinas ou só guardados como arquivo?
- [ ] Alguém vai apontar a pasta principal para a rede? A regra de controle em Pastas e arquivos já prevê esse caso.

## Telas

| Tela | O que a pessoa faz | O que o programa faz |
| --- | --- | --- |
| Configuração inicial | Escolhe a pasta principal | Grava a escolha e conta os certificados do Windows |
| Certificados | Vê empresa, CNPJ, validade e situação | Avisa os vencidos e os que vencem em até 30 dias |
| Importar certificado | Escolhe o .pfx e digita a senha | Mostra a empresa, instala no Windows e descarta a senha |
| Baixar notas | Escolhe empresa, competência, prestadas ou tomadas, e XML, PDF ou os dois | Mostra a pasta de destino e os últimos downloads |
| Escolher empresa | Busca e seleciona na lista | Mostra os certificados válidos em ordem alfabética e lê empresa e CNPJ deles |
| Matriz e filiais | Escolhe matriz e filiais juntas ou um CNPJ só, e pode incluir uma filial que não apareceu | Procura as filiais no Portal, guarda as que têm nota e consulta um CNPJ depois do outro |
| Quantas filiais | Responde no primeiro download da empresa, ou diz que não sabe | Usa o número para encerrar a procura mais cedo |
| Baixando | Acompanha ou para | Mostra as etapas e quantos PDFs já saíram |
| Resultado | Abre a pasta, refaz os PDFs que falharam ou segue para a conferência | Lista as notas, com as que têm problema primeiro |
| Nenhuma nota nova | Vê as notas já baixadas ou troca de empresa | Informa a hora em que o Portal libera nova consulta |
| Notas baixadas | Escolhe empresa, filial e mês, passa de nota em nota, vê o PDF e marca como conferida | Mostra só o que já foi baixado, abre no último download, filtra as que faltam conferir e guarda as marcações |
| Comparar com o Domínio | Escolhe o relatório de entradas exportado do Domínio | Separa o que falta, o que tem diferença, o que só existe no Domínio e o que confere |

A lista de escolha é do próprio programa e lê os certificados do Windows.

**Visual.** As cores abaixo já estão em `src/tema.rs`.

| Uso | Escuro (pré-definido) | Claro |
| --- | --- | --- |
| Fundo | #141415 | #f6f6f4 |
| Cartão | #19191b | #ffffff |
| Elevado | #232325 | #efefec |
| Texto | #ededed | #171717 |
| Texto secundário | #a1a1a6 | #525252 |
| Destaque | #5ec4a6 | #1f7a63 |

A letra é a Geist, com Geist Mono para valores, datas e CNPJ nas tabelas.

## Certificados e senha

O programa usa o repositório de certificados do usuário do Windows e nunca grava a senha.

- A importação instala o .pfx no repositório pessoal do usuário. A chave privada fica marcada como não exportável.
- Depois disso, o Windows faz a conexão segura com o Portal, sem o programa extrair a chave. A automação atual converte o .pfx em arquivos temporários; isso deixa de existir.
- Certificado vencido não aparece para seleção.
- Senha, chave e conteúdo do certificado nunca entram em log.

**Qual certificado serve.** O [manual da API, versão 1.1](https://www.gov.br/nfse/pt-br/biblioteca/documentacao-tecnica/documentacao-atual/manual-contribuintes-api-adn-snnfse-v1-1-20261103.pdf), de 03/11/2026, aceita o certificado da própria empresa, inclusive para filiais com a mesma raiz de CNPJ. Também passou a aceitar o de outra inscrição com procuração cadastrada no Portal de Serviços da Receita Federal.

Isso pode permitir usar só o certificado do escritório. Vale testar com uma empresa antes de contar com isso, e a primeira versão segue com o certificado de cada empresa.

## Pastas e arquivos

```
Pasta principal
└─ Padaria Modelo Ltda - 99999001000100
   └─ 2026-11
      ├─ Prestadas
      └─ Tomadas
         ├─ NFSe 418 - Oficina Exemplo.xml
         └─ NFSe 418 - Oficina Exemplo.pdf
```

- A empresa é reconhecida pelo CNPJ, para uma mudança de razão social não criar outra pasta.
- A competência vem do campo `dCompet` do XML, não da data de emissão.
- Prestada ou tomada depende da posição do CNPJ da empresa na nota. Nota em que ela é só intermediária vai para uma pasta Intermediadas.
- O Portal só entrega as notas do CNPJ consultado. No primeiro uso real, a consulta da matriz não trouxe nenhuma nota de filial, então cada filial tem a própria consulta, com o certificado da empresa. A pessoa pode baixar todos os estabelecimentos no mesmo download; o que o Portal recusar aparece no resultado e não impede os outros.
- A API não informa quais filiais existem. Ao baixar matriz e filiais, o programa pergunta pelos números a partir do 0001 e para depois de 15 seguidos sem nota. Guarda as que achou e só procura de novo depois de 30 dias.
- No primeiro download da empresa, o programa pergunta quantas filiais ela tem. Com o número, a procura para assim que achar todas e não se repete. Quem não sabe responde “Não sei”.
- Matriz e filiais têm pastas separadas, uma por CNPJ, mesmo se as notas vierem na mesma consulta. Vale o CNPJ que está na nota: se o prestador emitiu para o CNPJ da matriz, ela fica na matriz. Na nota entre matriz e filial, cada uma fica com a sua cópia.
- Se dois arquivos ficarem com o mesmo nome, o final da chave de acesso entra no nome.
- Baixar de novo não duplica: a chave de acesso identifica a nota.
- Os eventos de cancelamento e substituição também são guardados, e atualizam a situação e o PDF da nota.

**Uso por várias pessoas**

- O instalador é o mesmo para todos e não traz empresa, certificado nem caminho de pasta gravado.
- A instalação é só para o usuário atual, não pede administrador e cria o atalho na área de trabalho e no menu Iniciar.
- Desinstalar não apaga as notas baixadas, os certificados nem as preferências.
- A pasta principal fica salva no perfil do Windows da pessoa.
- O último NSU de cada CNPJ fica num arquivo de controle dentro da pasta principal. Quem começa com uma pasta vazia baixa tudo desde o início, sem depender do que um colega já baixou.
- Se duas pessoas usarem a mesma pasta, o programa trava a empresa durante o download, para uma não atropelar a outra.
- Falta testar se o intervalo de 1 hora do Portal vale por computador ou para a empresa inteira.

## API do Portal Nacional

A consulta é feita por número sequencial (NSU), não por mês. O programa busca tudo o que é novo desde a última consulta, e só depois separa por competência.

- **Endereço usado pela automação atual:** `GET https://adn.nfse.gov.br/contribuintes/DFe/{NSU}?lote=true&cnpjConsulta={CNPJ}`, com o certificado na conexão.
- **Resposta:** até 50 documentos por chamada, com o XML em base64 e gzip, segundo o uso da automação atual. O manual não informa esse limite.
- **Notas de outros meses:** vão para a pasta do mês delas, e a tela avisa. Se fossem descartadas, seria preciso recomeçar a sequência.
- **Último NSU:** guardado por CNPJ na pasta principal, e só avança depois que os XMLs do lote estiverem gravados. Assim, uma queda no meio não perde nota.
- **Filtro prestadas ou tomadas:** define quais notas vão para as pastas e de quais sai PDF. As outras ficam na pasta de controle, para não precisar consultar de novo.
- **Sem nota nova:** é preciso esperar 1 hora para consultar de novo, segundo as [perguntas frequentes oficiais](https://www.gov.br/nfse/pt-br/perguntas-frequentes/perguntas-frequentes-nfs-e-v1-5-20261123.pdf), item 6.7.
- **Nota que não aparece:** o município pode ainda não ter compartilhado com o Portal Nacional (item 6.6). O programa não deve afirmar que o mês está completo.

## PDF da nota

O programa precisa desenhar o PDF. A API que gerava o DANFSe foi suspensa em 03/08/2026, e o modelo a seguir é o da [Nota Técnica 008, versão 1.03.01](https://www.gov.br/nfse/pt-br/biblioteca/documentacao-tecnica/rtc/nt-008-se-cgnfse-danfse-20261215-v-1-03-01.pdf/@@display-file/file), de 15/12/2026. O `--pdf` da automação em Python usa essa API, então não deve ser levado para cá.

- Uma página A4 em retrato, com os blocos na ordem do Anexo I.
- QR Code de no mínimo 1,52 × 1,52 cm, que leva à consulta pública da nota.
- Títulos em Arial e conteúdo em Microsoft Sans Serif, de 6 a 9 pt.
- Campo sem informação no XML recebe um traço.
- Marca d’água CANCELADA ou SUBSTITUÍDA quando for o caso.

Quem programar deve seguir o Anexo I da nota técnica, porque esta lista é só um resumo.

**Retenções, IBS e CBS**

O PDF mostra todos os campos abaixo, com o valor que vier no XML. O programa não calcula imposto: só imprime e, onde o modelo manda, soma.

| Valor | Campo no PDF | Origem no XML |
| --- | --- | --- |
| ISS retido | Retenção do ISSQN e ISSQN apurado | `tpRetISSQN`, `vISSQN` |
| IRRF | IRRF | `vRetIRRF` |
| INSS retido | Contribuição previdenciária - retida | `vRetCP` |
| CSLL, PIS e Cofins retidos | Contribuições sociais - retidas | `vRetCSLL`; soma `vPis` e `vCofins` quando `tpRetPisCofins` = 1 |
| PIS e Cofins próprios | PIS e COFINS - débito apuração própria | `vPis`, `vCofins`; 0,00 quando `tpRetPisCofins` = 1 |
| IBS | Valor apurado estadual, municipal e total | `vIBSUF`, `vIBSMun`, `vIBSTot` |
| CBS | Valor total apurado - CBS | `vCBS` |
| Total retido | Total das retenções (ISSQN / federais) | `vTotalRet` |
| Líquido | Valor líquido da NFS-e | `vLiq` |
| Líquido com IBS/CBS | Valor líquido da NFS-e + IBS/CBS | `vTotNF`; usa `vLiq` se a nota não tiver o grupo IBS/CBS |

- CSLL, PIS e Cofins retidos não têm campos separados no modelo oficial. Saem somados em Contribuições sociais - retidas.
- As linhas de PIS e Cofins próprios só são impressas em notas com competência até dezembro de 2026.
- O bloco IBS/CBS também traz classificação, base de cálculo, reduções e alíquotas.
- A versão 1.03 incluiu o bloco do Simples Nacional, que pode ser omitido quando o prestador não é optante, e o DANFSe Especial, para operações sem ISSQN.

**Retenções separadas na tela**

A tela Notas baixadas mostra, ao lado do PDF, uma lista com ISS, IRRF, INSS, CSLL, PIS, Cofins e total retido. O PDF continua igual ao modelo oficial.

O XML nem sempre traz CSLL, PIS e Cofins retidos um a um. O campo `tpRetPisCofins` diz o que foi retido:

| Código | O que `vRetCSLL` traz | O que a tela mostra |
| --- | --- | --- |
| 0 | Nada retido | Um traço nos três |
| 1 | Só CSLL | CSLL de `vRetCSLL`, PIS de `vPis` e Cofins de `vCofins` |
| 2 | Só CSLL | CSLL de `vRetCSLL` |
| 5, 6 ou 8 | Só PIS, só Cofins ou só CSLL | O valor na linha correspondente |
| 3, 4, 7 ou 9 | A soma de duas ou três contribuições | Os valores separados pelas alíquotas, com aviso |

- Nos códigos 3 a 9, `vPis` e `vCofins` são o débito próprio do prestador, então não servem como valor retido.
- A separação usa 0,65% de PIS, 3% de Cofins e 1% de CSLL. Só vale se a soma calculada sobre o valor do serviço bater com `vRetCSLL`, com tolerância de 2 centavos. Se não bater, a tela mostra só o valor somado.
- A tabela segue a [documentação da NFE.io sobre a Nota Técnica 007](https://nfe.io/docs/documentacao/nota-fiscal-servico-eletronica/tributos-federais/layout-por-ambiente/). Falta conferir com o texto oficial e com XMLs reais.

## Baixar XML, PDF ou os dois

O PDF é montado a partir do XML, então o programa sempre baixa o XML, mesmo quando a pessoa pede só o PDF.

- **PDF:** a pasta da nota recebe só o PDF. O XML fica numa pasta de controle do programa, dentro da pasta principal.
- **XML:** a pasta recebe só o XML. O PDF pode ser gerado depois, sem consultar o Portal de novo.
- Na tela Notas baixadas, o PDF aparece mesmo que a pessoa tenha salvado só o XML.
- A escolha de empresa, filial e mês em Notas baixadas lê as pastas da pasta principal. Não consulta o Portal, e a empresa aparece mesmo sem certificado no computador.

## Conferência com o Domínio

A regra é a mesma do script de conferência que já existe: junta as notas do Portal com as do Domínio e aponta as diferenças.

- O relatório de Acompanhamento de Entradas não traz CNPJ nem ISS. A comparação é por número e nome do prestador, e confere valor e data.
- Número no formato ano mais sequencial (2026000000041) equivale a 41.
- Diferença de 1 centavo é arredondamento. Data com 1 dia de diferença merece aviso, não erro.
- A nota pode ter sido lançada pela data de emissão ou pela de competência. Qualquer uma das duas confere.
- Nota cancelada no Portal e lançada no Domínio aparece como diferença.
- Nota só no Domínio pode ser de prefeitura que ainda não envia ao Portal Nacional.
- A nota que está igual nos dois lados, com número, valor e data, é marcada como conferida sozinha. As outras continuam para conferir, e a comparação nunca desmarca nenhuma.
- O resultado pode ser exportado em planilha.

## Erros

| Situação | O que o programa faz |
| --- | --- |
| Certificado vencido, revogado ou inválido (E2210 a E2213) | Para e pede outro certificado |
| Sem procuração para o CNPJ (E2245) | Explica que o certificado não é da empresa nem tem procuração |
| Nenhum documento (E2220) | Mostra a tela Nenhuma nota nova, com o horário liberado |
| Portal fora do ar ou pedindo pausa | Tenta de novo com espera crescente e mantém o ponto em que parou |
| Falha ao gerar um PDF | Mantém o XML, segue com as outras notas e oferece Tentar de novo |
| Pasta principal inacessível | Avisa antes de consultar o Portal |

## Pronto quando

- [ ] Uma pessoa do fiscal baixa um mês inteiro sem ajuda e sem digitar senha.
- [ ] As notas de um mês já conferido batem com as que a automação atual baixou.
- [ ] Interromper no meio e abrir de novo não perde nem duplica nota.
- [ ] Uma nota cancelada sai com a marca d’água no PDF.
- [ ] O PDF confere com o que o Portal Nacional gera para a mesma nota.
- [ ] Em uma nota com retenções e outra com IBS/CBS, cada valor do PDF é igual ao do XML.

## Ordem de construção

1. Levar para o aplicativo a consulta que já funciona, usando o certificado do Windows.
2. Gravar nas pastas por empresa, competência e tipo.
3. Gerar o PDF no modelo oficial.
4. Montar as telas.
5. Testar com uma empresa real e só então passar para o fiscal.

Antes do passo 1, confira a versão mais atual da automação em Python, porque a que serviu de base aqui pode estar desatualizada.
