; Instalador do programa, para o Inno Setup 6.
; Primeiro: cargo build --release
; Depois: iscc instalador\notas-de-servico.iss
; Sai em target\instalador\instalar-notas-de-servico.exe

#define Nome "Notas de serviço"
#define Programa "baixar-nfse.exe"
#define Origem "..\target\release\" + Programa

[Setup]
; Não mude o AppId: é por ele que uma versão nova substitui a anterior.
AppId={{6B0E5B0C-3E0B-4B57-9C55-2E8D1B7A4F16}
AppName={#Nome}
AppVersion={#GetVersionNumbersString(Origem)}
AppVerName={#Nome}
; Instala só para o usuário atual, sem pedir senha de administrador.
PrivilegesRequired=lowest
DefaultDirName={autopf}\{#Nome}
DisableProgramGroupPage=yes
DisableDirPage=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
SetupIconFile=..\icone\notas-de-servico.ico
UninstallDisplayIcon={app}\{#Programa}
OutputDir=..\target\instalador
OutputBaseFilename=instalar-notas-de-servico
WizardStyle=modern

[Languages]
Name: "ptbr"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"

[Files]
Source: "{#Origem}"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autodesktop}\{#Nome}"; Filename: "{app}\{#Programa}"
Name: "{autoprograms}\{#Nome}"; Filename: "{app}\{#Programa}"

[Run]
Filename: "{app}\{#Programa}"; Description: "Abrir o programa"; Flags: nowait postinstall skipifsilent
