# Instala, confere os atalhos e desinstala. Roda no GitHub Actions.
$ErrorActionPreference = "Stop"

function Executar($arquivo) {
    $processo = Start-Process $arquivo -ArgumentList "/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART" -PassThru -Wait
    if ($processo.ExitCode -ne 0) { throw "$arquivo terminou com o código $($processo.ExitCode)" }
}

# O nome é procurado sem acento, para não depender da codificação deste arquivo.
function Atalhos {
    foreach ($pasta in "Desktop", "Programs") {
        Get-ChildItem ([Environment]::GetFolderPath($pasta)) -Filter "Notas de servi*.lnk"
    }
}

Executar "target/instalador/instalar-notas-de-servico.exe"

$atalhos = @(Atalhos)
if ($atalhos.Count -ne 2) { throw "esperava um atalho na área de trabalho e um no menu Iniciar, e achei $($atalhos.Count)" }
$shell = New-Object -ComObject WScript.Shell
foreach ($atalho in $atalhos) {
    $programa = $shell.CreateShortcut($atalho.FullName).TargetPath
    if (-not (Test-Path $programa)) { throw "$($atalho.FullName) aponta para $programa, que não existe" }
    Write-Host "$($atalho.FullName) -> $programa"
}
$original = (Get-FileHash "target/release/baixar-nfse.exe").Hash
if ((Get-FileHash $programa).Hash -ne $original) { throw "o programa instalado não é o que foi gerado" }

# Instalar por cima, como em uma atualização, não duplica o atalho.
Executar "target/instalador/instalar-notas-de-servico.exe"
if (@(Atalhos).Count -ne 2) { throw "a segunda instalação mudou os atalhos" }

Executar (Join-Path (Split-Path $programa) "unins000.exe")
# O desinstalador continua por um instante em outro processo.
for ($i = 0; $i -lt 20 -and ((Test-Path $programa) -or @(Atalhos).Count); $i++) { Start-Sleep 1 }
if ((Test-Path $programa) -or @(Atalhos).Count) { throw "a desinstalação deixou arquivos" }
Write-Host "Instalação, atalhos e desinstalação conferidos."
