; Makes the installer of BotBullpen for Windows. `installer/build.ps1` compiles it and gives:
;   Version         of Cargo.toml
;   ProgramFile     the program, already compiled
;   PackageFolder   what the example `package_files` made: `imagens` and `licencas`
; It asks for no administrator: everything goes to folders of the user.

#if Ver < EncodeVer(6, 7, 0)
  #error O instalador precisa do Inno Setup 6.7 ou mais novo, por causa das cores.
#endif

#define Name "BotBullpen"
#define Program Name + ".exe"

; Whoever tests the installer gives a folder in TestSettingsFolder. Then it never touches the settings nor makes a
; shortcut for that person.
#ifdef TestSettingsFolder
  #define SettingsFolder TestSettingsFolder
#else
  #define SettingsFolder "{userappdata}\" + Name
#endif

[Setup]
; Windows knows by it that a newer version is the same program. It never changes.
AppId={{BC40CAF4-4133-4C63-8F8E-E4B40357F151}
AppName={#Name}
AppVersion={#Version}
VersionInfoVersion={#Version}
UninstallDisplayName={#Name}
UninstallDisplayIcon={app}\{#Program}
PrivilegesRequired=lowest
; The oldest one where a program made by this version of Rust works.
MinVersion=10.0
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
DefaultDirName={autopf}\{#Name}
DisableWelcomePage=no
DisableProgramGroupPage=yes
OutputBaseFilename={#Name}-Setup-{#Version}
SolidCompression=yes
; Setup would offer to close the program by itself, in the middle of the work of the agents. The code below asks the
; user to do it.
CloseApplications=no

; The colors of the panels of the program (desktop/src/screen/theme.rs), light and dark as Windows is.
WizardStyle=modern dynamic hidebevels
WizardBackColor=#f3e7cf
WizardBackColorDynamicDark=#2f2424
SetupIconFile=..\desktop\icon\botbullpen.ico
; One picture for each scale of the screen. Setup takes the one that fits.
WizardImageFile={#PackageFolder}\imagens\escritorio-*.png
WizardImageFileDynamicDark={#PackageFolder}\imagens\escritorio-*.png
WizardSmallImageFile={#PackageFolder}\imagens\icone-*.png
WizardSmallImageFileDynamicDark={#PackageFolder}\imagens\icone-*.png
WizardSmallImageBackColor=none
WizardSmallImageBackColorDynamicDark=none

[Languages]
Name: "ptbr"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"

[Messages]
; The usual text asks to close every other program, and this one does not need it.
WelcomeLabel2=O [name/ver] vai ser instalado só para você, sem pedir senha de administrador.%n%nEle trabalha com o Git e com os agentes do seu computador, como o Claude Code e o Gemini. Se faltar algum, o programa mostra quando abrir.
; The usual texts with "Onde" and "para", as in the program. Only the ones of pages and dialogs that this installer shows.
ExitSetupMessage=A Instalação não está completa. Se você sair agora o programa não será instalado.%n%nVocê pode executar o instalador novamente outra hora para completar a instalação.%n%nSair do instalador?
ClickNext=Clique em Avançar para continuar ou em Cancelar para sair do instalador.
SelectDirDesc=Onde o [name] deve ser instalado?
SelectDirBrowseLabel=Para continuar clique em Avançar. Se você gostaria de selecionar uma pasta diferente, clique em Procurar.
DiskSpaceWarning=O instalador requer pelo menos %1 KB de espaço livre para instalar mas o drive selecionado só tem %2 KB disponíveis.%n%nVocê quer continuar de qualquer maneira?
WizardReady=Pronto para Instalar
ReadyLabel1=O instalador está agora pronto para começar a instalar o [name] no seu computador.
ReadyLabel2a=Clique em Instalar para continuar com a instalação ou clique em Voltar se você quer revisar ou mudar quaisquer configurações.
ReadyLabel2b=Clique em Instalar para continuar com a instalação.
WizardPreparing=Preparando para Instalar
PreparingDesc=O instalador está se preparando para instalar o [name] no seu computador.
PreviousInstallNotCompleted=A instalação/remoção de um programa anterior não foi completada. Você precisará reiniciar o computador para completar essa instalação.%n%nApós reiniciar seu computador execute o instalador novamente para completar a instalação do [name].
CannotContinue=O instalador não pode continuar. Por favor clique em Cancelar para sair.
ClickFinish=Clique em Concluir para sair do Instalador.
FinishedRestartLabel=Para completar a instalação do [name], o instalador deve reiniciar seu computador. Você gostaria de reiniciar agora?
FinishedRestartMessage=Para completar a instalação do [name], o instalador deve reiniciar seu computador.%n%nVocê gostaria de reiniciar agora?
UninstalledAndNeedsRestart=Para completar a desinstalação do %1, seu computador deve ser reiniciado.%n%nVocê gostaria de reiniciar agora?

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#ProgramFile}"; DestDir: "{app}"; DestName: "{#Program}"; Flags: ignoreversion
; The button "Abrir a pasta das licenças" of the program looks for this folder.
Source: "{#PackageFolder}\licencas\*"; DestDir: "{app}\licencas"; Flags: ignoreversion

[Icons]
#ifndef TestSettingsFolder
Name: "{autoprograms}\{#Name}"; Filename: "{app}\{#Program}"
Name: "{autodesktop}\{#Name}"; Filename: "{app}\{#Program}"; Tasks: desktopicon
#endif

[Run]
Filename: "{app}\{#Program}"; Description: "{cm:LaunchProgram,{#Name}}"; Flags: nowait postinstall skipifsilent

[Code]
const
  ProgramIsOpen = 'O {#Name} está aberto. Se houver agentes trabalhando, espere ou pare o trabalho deles. ' +
    'Depois feche o programa e tente de novo.';

{ Windows does not let anybody write in the file of a program that is running. Nothing is added to the file. An antivirus
  also holds a file for a moment after it is new, so only a file that stays in use is of an open program. }
function IsProgramOpen: Boolean;
var
  ProgramFile: String;
  Attempt: Integer;
begin
  ProgramFile := ExpandConstant('{app}\{#Program}');
  Result := FileExists(ProgramFile);
  for Attempt := 1 to 10 do
    if Result then
    begin
      Result := not SaveStringToFile(ProgramFile, '', True);
      if Result then
        Sleep(500);
    end;
end;

{ False when the user gave up. Without anybody to answer, it gives up too: the work of the agents is never stopped. }
function WaitUntilProgramIsClosed: Boolean;
begin
  Result := True;
  while Result and IsProgramOpen do
    Result := SuppressibleMsgBox(ProgramIsOpen, mbError, MB_RETRYCANCEL, IDCANCEL) = IDRETRY;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  if not WaitUntilProgramIsClosed then
    Result := ProgramIsOpen;
end;

function InitializeUninstall: Boolean;
begin
  Result := WaitUntilProgramIsClosed;
end;

{ The settings stay, unless the user says otherwise. "No" is the button that is already chosen. }
procedure AskAboutSettings;
var
  Folder: String;
begin
  Folder := ExpandConstant('{#SettingsFolder}');
  if UninstallSilent or not DirExists(Folder) then
    Exit;
  if SuppressibleMsgBox('Apagar também as suas configurações e o registro de falhas? Isto não tem volta.' + #13#10#13#10 +
    'Se você for instalar o {#Name} de novo, escolha "Não".' + #13#10#13#10 + Folder,
    mbConfirmation, MB_YESNO or MB_DEFBUTTON2, IDNO) <> IDYES then
    Exit;
  if not DelTree(Folder, True, True, True) then
    SuppressibleMsgBox('Não deu para apagar tudo. O que sobrou está em:' + #13#10#13#10 + Folder, mbError, MB_OK, IDOK);
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usPostUninstall then
    AskAboutSettings;
end;
