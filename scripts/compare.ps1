# Times paint.net and Paint-Craft on this PC: starting with a large picture, memory and processor use.
# It changes nothing in either app. Close both apps before you run it.
param([string]$PaintNet, [string]$PaintCraft, [int]$Rounds = 5)

function Find-App($given, $places) {
    foreach ($p in @($given) + $places) { if ($p -and (Test-Path -LiteralPath $p)) { return $p } }
    return $null
}
$apps = @(
    @{ Name = 'paint.net'; Process = 'paintdotnet'; Path = (Find-App $PaintNet @("$env:ProgramFiles\paint.net\paintdotnet.exe", "$env:LOCALAPPDATA\Microsoft\WindowsApps\paintdotnet.exe")) },
    @{ Name = 'Paint-Craft'; Process = 'Paint-Craft'; Path = (Find-App $PaintCraft @("$env:LOCALAPPDATA\Programs\Paint-Craft\Paint-Craft.exe", "$env:USERPROFILE\Downloads\Paint-Craft.exe")) }
)
foreach ($a in $apps) {
    if (-not $a.Path) { Write-Host "$($a.Name) wasn't found, so it is left out. Name its .exe with -PaintNet or -PaintCraft." }
    elseif (Get-Process -Name $a.Process -ErrorAction SilentlyContinue) { Write-Host "$($a.Name) is open. Save your work, close it, and run this again."; exit 1 }
}
$apps = @($apps | Where-Object { $_.Path })
if ($apps.Count -eq 0) { exit 1 }

# A picture of 6000 by 4000, with enough in it that reading it takes work.
$file = Join-Path $env:TEMP 'speed-test.png'
Add-Type -AssemblyName System.Drawing
$b = New-Object System.Drawing.Bitmap 6000, 4000
$g = [System.Drawing.Graphics]::FromImage($b)
$r = New-Object System.Random 1
for ($i = 0; $i -lt 3000; $i++) {
    $brush = New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(120, $r.Next(256), $r.Next(256), $r.Next(256)))
    $g.FillEllipse($brush, $r.Next(-200, 6000), $r.Next(-200, 4000), $r.Next(20, 500), $r.Next(20, 500))
    $brush.Dispose()
}
$g.Dispose(); $b.Save($file, [System.Drawing.Imaging.ImageFormat]::Png); $b.Dispose()

function Measure-Start($app) {
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    Start-Process -FilePath $app.Path -ArgumentList "`"$file`""
    $p = $null
    # Both apps put the picture's name in the title once it is open.
    while ($clock.Elapsed.TotalSeconds -lt 60) {
        $p = Get-Process -Name $app.Process -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowTitle -like '*speed-test*' } | Select-Object -First 1
        if ($p) { break }
        Start-Sleep -Milliseconds 5
    }
    $ms = $clock.ElapsedMilliseconds
    if (-not $p) {
        Write-Host "$($app.Name) didn't show the picture within a minute."
        return $null
    }
    Start-Sleep -Seconds 3
    $p.Refresh()
    $out = @{ Ms = $ms; Memory = $p.PrivateMemorySize64 / 1MB; Cpu = $p.TotalProcessorTime.TotalSeconds }
    [void]$p.CloseMainWindow()
    if (-not $p.WaitForExit(8000)) { $p.Kill(); [void]$p.WaitForExit(5000) }
    Start-Sleep -Milliseconds 700
    return $out
}
function Middle($v) { $s = @($v | Sort-Object); return $s[[int][math]::Floor($s.Count / 2)] }

$all = @{}
foreach ($a in $apps) { $all[$a.Name] = @() }
# In turns, so that whatever else the PC does is shared. The first round only warms up the disk cache.
for ($n = 0; $n -le $Rounds; $n++) {
    foreach ($a in $apps) {
        $m = Measure-Start $a
        if ($n -gt 0 -and $m) { $all[$a.Name] += $m }
    }
    Write-Host "Round $n of $Rounds done"
}
Remove-Item -LiteralPath $file

Write-Host "`nThe middle of $Rounds rounds:"
foreach ($a in $apps) {
    $v = $all[$a.Name]
    if ($v.Count) {
        '{0,-12} start and open a 24-megapixel picture: {1,6:N0} ms    memory: {2,5:N0} MB    processor time: {3:N1} s' -f $a.Name, (Middle $v.Ms), (Middle $v.Memory), (Middle $v.Cpu)
    }
}
