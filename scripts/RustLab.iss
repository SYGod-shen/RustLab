; ISCC is invoked by build-setup.ps1 with the version and hash of the packaged EXE.
[Setup]
AppId=RustLab
AppName=RustLab
AppVersion={#AppVersion}
VersionInfoVersion={#AppVersion}.0
VersionInfoProductName=RustLab
VersionInfoDescription=RustLab 安装程序
DefaultDirName={localappdata}\Programs\RustLab
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
DisableWelcomePage=no
DisableDirPage=no
DisableProgramGroupPage=yes
DisableFinishedPage=no
WizardStyle=modern
SetupIconFile=..\crates\rustlab-app\RustLab.ico
UninstallDisplayIcon={app}\RustLab.exe
OutputBaseFilename=RustLab-{#AppVersion}-Setup-x64
CloseApplications=no
RestartApplications=no
SetupMutex=RustLabSetupPerSession
Compression=lzma2
SolidCompression=yes

[Languages]
Name: "zhcn"; MessagesFile: "{#LanguageFile}"

[Messages]
WelcomeLabel2=将为当前用户安装 RustLab {#AppVersion}。%n%n请保存练习并关闭 RustLab。升级时请保留原安装目录。%n%n安装程序不会下载 Rust 工具链。卸载时会保留课程项目和学习记录。

[Tasks]
Name: "desktopicon"; Description: "创建桌面快捷方式"; Flags: unchecked

[Files]
Source: "{#AppFile}"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\RustLab"; Filename: "{app}\RustLab.exe"; WorkingDir: "{app}"
Name: "{userdesktop}\RustLab"; Filename: "{app}\RustLab.exe"; WorkingDir: "{app}"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\RustLab\Setup"; ValueType: string; ValueName: "InstalledHash"; ValueData: "{#AppHash}"; Flags: uninsdeletevalue uninsdeletekeyifempty

[Run]
Filename: "{app}\RustLab.exe"; Description: "启动 RustLab"; WorkingDir: "{app}"; Flags: nowait postinstall skipifsilent unchecked

[Code]
const
  OldHash = '14b8e88e491882648f1195575cbb438df700dbbfea617a86ddd1f191b9188689';
  UninstallKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\RustLab_is1';
  Busy = '无法独占访问 RustLab.exe。请保存工作并关闭 RustLab，检查文件权限后重试。';

function OpenExisting(Name: String; Access, Sharing, Security, Disposition, Flags, Template: Integer): Integer;
  external 'CreateFileW@kernel32.dll stdcall';
function ReleaseFile(Handle: Integer): Boolean;
  external 'CloseHandle@kernel32.dll stdcall';

function Available(Path: String): Boolean;
var
  H: Integer;
begin
  Result := True;
  if not FileExists(Path) then exit;
  { OPEN_EXISTING, write access without sharing. Never terminate a process. }
  H := OpenExisting(Path, $40000000, 0, 0, 3, 0, 0);
  Result := H <> -1;
  if Result then ReleaseFile(H);
end;

function LinkConflict(Path, Target: String): Boolean;
var
  Shell, Folder, Item, Link: Variant;
begin
  Result := FileExists(Path);
  if not Result then exit;
  try
    Shell := CreateOleObject('Shell.Application');
    Folder := Shell.NameSpace(ExtractFileDir(Path));
    Item := Folder.ParseName(ExtractFileName(Path));
    Link := Item.GetLink;
    Result := CompareText(Link.Path, Target) <> 0;
  except
    Result := True;
  end;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Target, OldDir, DefaultExe, Hash, InstalledHash: String;
begin
  Target := ExpandConstant('{app}\RustLab.exe');
  DefaultExe := ExpandConstant('{localappdata}\Programs\RustLab\RustLab.exe');
  Result := '已检测到其他安装位置。请选用原目录，或先卸载旧程序后再更换目录。';
  if RegQueryStringValue(HKCU, UninstallKey, 'InstallLocation', OldDir) then begin
    if CompareText(AddBackslash(OldDir) + 'RustLab.exe', Target) <> 0 then exit;
  end else if FileExists(DefaultExe) and (CompareText(Target, DefaultExe) <> 0) then exit;

  Result := '同名快捷方式指向其他程序。请先检查开始菜单和桌面的 RustLab 快捷方式。';
  if LinkConflict(ExpandConstant('{userprograms}\RustLab.lnk'), Target) then exit;
  if WizardIsTaskSelected('desktopicon') and LinkConflict(ExpandConstant('{userdesktop}\RustLab.lnk'), Target) then exit;

  Result := Busy;
  if not Available(Target) then exit;
  if FileExists(Target) then begin
    Result := '无法确认已有 RustLab.exe 的版本。为保护原文件，请先核实来源或选择空目录。';
    Hash := GetSHA256OfFile(Target);
    if (CompareText(Hash, '{#AppHash}') <> 0) and
       not ((CompareText(Target, DefaultExe) = 0) and (CompareText(Hash, OldHash) = 0)) and
       not (RegKeyExists(HKCU, UninstallKey) and
            RegQueryStringValue(HKCU, 'Software\RustLab\Setup', 'InstalledHash', InstalledHash) and
            (CompareText(Hash, InstalledHash) = 0)) then exit;
  end;
  Result := '';
end;

function InitializeUninstall(): Boolean;
begin
  Result := Available(ExpandConstant('{app}\RustLab.exe'));
  if not Result then SuppressibleMsgBox(Busy, mbError, MB_OK, IDOK);
end;
