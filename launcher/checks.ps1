$ErrorActionPreference='Stop'
$sid=[Security.Principal.WindowsIdentity]::GetCurrent().User.Value
$name="SoundSpace Phoenix $sid"
if($env:SS_ENABLE -eq '0'){
 if(Test-Path -LiteralPath $env:SS_LINK){[IO.File]::Delete($env:SS_LINK)}
 $folder=(New-Object -ComObject Schedule.Service)
 $folder.Connect()
 try{$folder.GetFolder('\').DeleteTask($name,0)}catch{if($_.Exception.HResult -ne -2147024894 -and $_.Exception.InnerException.HResult -ne -2147024894){throw}}
 exit 0
}
$link=(New-Object -ComObject WScript.Shell).CreateShortcut($env:SS_LINK)
$link.TargetPath=$env:SS_LAUNCHER
$link.Arguments='--check-phoenix'
$link.Save()
try{
 $service=New-Object -ComObject Schedule.Service
 $service.Connect()
 $t=$service.NewTask(0)
 $t.Principal.UserId=$sid
 $t.Principal.LogonType=3
 $t.RegistrationInfo.Description='SoundSpace Phoenix update check. No automatic changes.'
 $t.Settings.DisallowStartIfOnBatteries=$false
 $t.Settings.StopIfGoingOnBatteries=$false
 $t.Settings.ExecutionTimeLimit='PT0S'
 $trigger=$t.Triggers.Create(0)
 $tests=@("$env:LOCALAPPDATA\Discord\Discord.exe","$env:ProgramData\$env:USERNAME\Discord\Discord.exe")|ForEach-Object {"Data[@Name='NewProcessName']='"+[Security.SecurityElement]::Escape($_)+"'"}
 $trigger.Subscription="<QueryList><Query Id='0' Path='Security'><Select Path='Security'>*[System[EventID=4688] and EventData[("+($tests -join ' or ')+") and Data[@Name='SubjectUserSid']='$sid']]</Select></Query></QueryList>"
 $action=$t.Actions.Create(0)
 $action.Path=$env:SS_LAUNCHER
 $action.Arguments='--check-phoenix'
 $service.GetFolder('\').RegisterTaskDefinition($name,$t,6,$sid,$null,3)|Out-Null
 'task'
}catch{'startup'}
