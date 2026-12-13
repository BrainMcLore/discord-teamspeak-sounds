function Get-PhoenixEncoder($TempDir) {
 $cache=Join-Path $env:LOCALAPPDATA 'DiscordTeamSpeakSounds\launcher\encoder'
 $ff=Join-Path $cache 'ffmpeg-9.0.2.exe'
 $expected='3256173F3F8BFFD7DF12227C68ADF68025EDB1832273A9530688A7BB1ED8EDEC'
 if((Test-Path -LiteralPath $ff) -and (Get-FileHash -LiteralPath $ff).Hash -eq $expected){return $ff}
 Write-Host 'Downloading FFmpeg 9.0.2 from PyPI and verifying SHA-256...'
 $archive=Join-Path $TempDir 'encoder.zip'
 $binary=Join-Path $TempDir 'encoder.exe'
 try{
  Add-Type -AssemblyName System.IO.Compression.FileSystem
  $url='https://files.pythonhosted.org/packages/d9/07/73b19acba7237928a8199c5526d9370b842bf51db457c4cbe835d7d2b9cd/imageio_ffmpeg-0.8.2-py3-none-win_amd64.whl'
  (New-Object Net.WebClient).DownloadFile($url,$archive)
  if((Get-FileHash $archive).Hash -ne 'c5d528e1daa9c17c71d7a600c31e1a0983ca739a20dd014159b2b7431b0b1ea7'){throw 'Encoder download checksum mismatch.'}
  $zip=[IO.Compression.ZipFile]::OpenRead($archive)
  try{
   $entry=$zip.GetEntry('imageio_ffmpeg/binaries/ffmpeg-win-x86_64-v9.0.2.exe')
   [IO.Compression.ZipFileExtensions]::ExtractToFile($entry,$binary)
  }finally{$zip.Dispose()}
  if((Get-FileHash $binary).Hash -ne $expected){throw 'Encoder checksum mismatch.'}
  [IO.Directory]::CreateDirectory($cache)|Out-Null
  [IO.File]::Copy($binary,$ff,$true)
  return $ff
 }finally{[IO.File]::Delete($archive);[IO.File]::Delete($binary)}
}

function Invoke-Phoenix($Target,$Action,$Manifest,$Pack) {
 $exe=Join-Path $Target 'Discord.exe'
 $backup="$exe.soundspace-original.exe"
 $stamp="$exe.soundspace.sha256"
 $saved=Test-Path -LiteralPath $backup
 $source=if($saved){$backup}else{$exe}
 Write-Host "Phoenix: $exe"
 if($saved){
  $hash=(Get-FileHash -LiteralPath $exe).Hash
  if(!(Test-Path -LiteralPath $stamp) -or $hash -ne [IO.File]::ReadAllText($stamp)){throw 'Client changed since apply. Refusing to overwrite this version.'}
 }
 if($Action -eq 'Status'){Write-Host "Patched: $saved";return}
 if($Action -eq 'Restore' -and !$saved){Write-Host 'Already original.';return}
 $sig=Get-AuthenticodeSignature -LiteralPath $source
 if($sig.Status -ne 'Valid' -or $sig.SignerCertificate.Subject -notlike 'CN=Discord Inc.,*'){throw 'Cannot verify original Discord signature.'}
 $tmp=Join-Path $Target ('soundspace-'+[guid]::NewGuid().ToString('N'))
 $new="$tmp.exe"
 $initial=(Get-FileHash -LiteralPath $exe).Hash
 try {
  if($Action -eq 'Restore'){
   [IO.File]::Copy($backup,$new)
  }else{
   Write-Host 'Experimental Phoenix patch invalidates the Discord signature. Restore to undo.'
   New-Item -ItemType Directory -Path $tmp | Out-Null
   foreach($key in $Manifest.Keys){
    $file=$Manifest[$key].file
    Copy-Item -LiteralPath (Join-Path $Pack "sounds\$file") -Destination $tmp
   }
   $ff=Get-PhoenixEncoder $tmp
   & (Join-Path $PSScriptRoot 'SoundSpace-Phoenix.exe') $source $tmp $new $ff
   if($LASTEXITCODE -ne 0){throw 'Phoenix conversion failed. No changes applied.'}
  }
  if((Get-Item -LiteralPath $new).Length -ne (Get-Item -LiteralPath $source).Length){throw 'Invalid output size.'}
  if((Get-FileHash -LiteralPath $exe).Hash -ne $initial){throw 'Discord changed during conversion.'}
  $next=(Get-FileHash -LiteralPath $new).Hash
  if($Action -eq 'Apply'){
   [IO.File]::WriteAllText($stamp,$next)
   try {
    if($saved){[IO.File]::Replace($new,$exe,"$tmp.old")}
    else{[IO.File]::Replace($new,$exe,$backup)}
   }catch{
    if($saved){[IO.File]::WriteAllText($stamp,$initial)}
    throw
   }
  }else{
   [IO.File]::Replace($new,$exe,"$tmp.old")
   [IO.File]::Delete($backup)
   [IO.File]::Delete($stamp)
  }
  Write-Host "Phoenix $Action OK"
 }finally{
  [IO.File]::Delete($new)
  [IO.File]::Delete("$tmp.old")
  if(Test-Path -LiteralPath $tmp){
   foreach($key in $Manifest.Keys){[IO.File]::Delete((Join-Path $tmp $Manifest[$key].file))}
   [IO.Directory]::Delete($tmp)
  }
 }
}
