# Makes the Polish prompts for polski.bas (the WAV files next to this script).
#
# With a Polish voice installed (Windows Settings > Time & language > Speech >
# Add voices > Polski), it uses that voice. Without one it uses an English
# voice given the Polish pronunciation sound by sound (IPA): understandable,
# but with an accent. Run it again after adding the Polish voice, then compile
# polski.bas again:
#     powershell -ExecutionPolicy Bypass -File examples\polski-voice\make-voices.ps1

$here = Split-Path -Parent $MyInvocation.MyCommand.Path

# file, Polish text, and the same in IPA for an English voice
$prompts = @(
    @("wrzuc50",   "Proszę wrzucić pięćdziesiąt centów.",              "ˈpɹɔʃɛ ˈvʒutʃitʃ pjɛnˈdʒɛʃɔnt ˈtsɛntuf"),
    @("reszta",    "Proszę wrzucić resztę należności.",                "ˈpɹɔʃɛ ˈvʒutʃitʃ ˈɹɛʃtɛ nalɛʒˈnɔʃtʃi"),
    @("dziekuje",  "Dziękuję, Pete.",                                  "dʒɛŋˈkujɛ"),
    @("odloz",     "Proszę odłożyć słuchawkę i spróbować ponownie.",   "ˈpɹɔʃɛ ɔdˈwɔʒɪtʃ swuˈhafkɛ i spɹuˈbɔvatʃ pɔˈnɔvnjɛ")
)

# 16-bit mono PCM samples with the silence before and after cut off
function Save-Trimmed([int16[]]$v, [int]$rate, [string]$path) {
    $th = 300; $n = $v.Length
    $a = 0; while ($a -lt $n -and [Math]::Abs($v[$a]) -lt $th) { $a++ }
    $b = $n - 1; while ($b -gt $a -and [Math]::Abs($v[$b]) -lt $th) { $b-- }
    $a = [Math]::Max(0, $a - [int]($rate / 100)); $b = [Math]::Min($n - 1, $b + [int]($rate / 20))
    $len = $b - $a + 1
    $out = New-Object System.IO.MemoryStream; $w = New-Object System.IO.BinaryWriter($out)
    $w.Write([Text.Encoding]::ASCII.GetBytes("RIFF")); $w.Write([int](36 + $len * 2)); $w.Write([Text.Encoding]::ASCII.GetBytes("WAVEfmt "))
    $w.Write([int]16); $w.Write([int16]1); $w.Write([int16]1); $w.Write([int]$rate); $w.Write([int]($rate * 2)); $w.Write([int16]2); $w.Write([int16]16)
    $w.Write([Text.Encoding]::ASCII.GetBytes("data")); $w.Write([int]($len * 2))
    for ($i = $a; $i -le $b; $i++) { $w.Write($v[$i]) }
    $w.Flush(); [IO.File]::WriteAllBytes($path, $out.ToArray())
    "{0}: {1:N2} s" -f (Split-Path -Leaf $path), ($len / $rate)
}

# a Polish voice from Windows' newer speech system, if there is one
$polish = $null
try {
    [void][Windows.Media.SpeechSynthesis.SpeechSynthesizer, Windows.Media.SpeechSynthesis, ContentType = WindowsRuntime]
    [void][Windows.Storage.Streams.DataReader, Windows.Storage.Streams, ContentType = WindowsRuntime]
    $polish = [Windows.Media.SpeechSynthesis.SpeechSynthesizer]::AllVoices | Where-Object { $_.Language -like "pl*" } | Select-Object -First 1
} catch { }

# or one the older speech system knows (a Polish SAPI voice from elsewhere)
Add-Type -AssemblyName System.Speech
$probe = New-Object System.Speech.Synthesis.SpeechSynthesizer
$sapiPolish = $probe.GetInstalledVoices() | Where-Object { $_.Enabled -and $_.VoiceInfo.Culture.Name -like "pl*" } | Select-Object -First 1
"Voices on this computer: " + (($probe.GetInstalledVoices() | ForEach-Object { "$($_.VoiceInfo.Name) ($($_.VoiceInfo.Culture.Name))" }) -join ", ")
$probe.Dispose()

if ($polish) {
    "Using the Polish voice $($polish.DisplayName)"
    Add-Type -AssemblyName System.Runtime.WindowsRuntime
    $asTask = [System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object { $_.Name -eq "AsTask" -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1' } | Select-Object -First 1
    function Wait-Op($op, [Type]$t) { $task = $asTask.MakeGenericMethod($t).Invoke($null, @($op)); $task.Wait(); $task.Result }
    $synth = New-Object Windows.Media.SpeechSynthesis.SpeechSynthesizer
    $synth.Voice = $polish
    foreach ($p in $prompts) {
        $stream = Wait-Op ($synth.SynthesizeTextToStreamAsync($p[1])) ([Windows.Media.SpeechSynthesis.SpeechSynthesisStream])
        $reader = New-Object Windows.Storage.Streams.DataReader($stream.GetInputStreamAt(0))
        $size = [uint32]$stream.Size
        [void](Wait-Op ($reader.LoadAsync($size)) ([uint32]))
        $wav = New-Object byte[] $size; $reader.ReadBytes($wav)
        # the WAV's format and sound data
        $at = 12; $rate = 16000; $data = $null
        while ($at + 8 -le $wav.Length) {
            $id = [Text.Encoding]::ASCII.GetString($wav, $at, 4); $len = [BitConverter]::ToInt32($wav, $at + 4)
            if ($id -eq "fmt ") { $rate = [BitConverter]::ToInt32($wav, $at + 12) }
            if ($id -eq "data") { $data = $wav[($at + 8)..($at + 7 + [Math]::Min($len, $wav.Length - $at - 8))] }
            $at += 8 + $len + ($len % 2)
        }
        $v = New-Object 'int16[]' ($data.Length / 2); [Buffer]::BlockCopy($data, 0, $v, 0, $v.Length * 2)
        Save-Trimmed $v $rate (Join-Path $here "$($p[0]).wav")
    }
} elseif ($sapiPolish) {
    "Using the Polish voice $($sapiPolish.VoiceInfo.Name)"
    $fmt = New-Object System.Speech.AudioFormat.SpeechAudioFormatInfo(16000, [System.Speech.AudioFormat.AudioBitsPerSample]::Sixteen, [System.Speech.AudioFormat.AudioChannel]::Mono)
    foreach ($p in $prompts) {
        $s = New-Object System.Speech.Synthesis.SpeechSynthesizer
        $s.SelectVoice($sapiPolish.VoiceInfo.Name)
        $ms = New-Object System.IO.MemoryStream
        $s.SetOutputToAudioStream($ms, $fmt); $s.Speak($p[1]); $s.Dispose()
        $raw = $ms.ToArray(); $v = New-Object 'int16[]' ($raw.Length / 2); [Buffer]::BlockCopy($raw, 0, $v, 0, $raw.Length)
        Save-Trimmed $v 16000 (Join-Path $here "$($p[0]).wav")
    }
} else {
    "No Polish voice installed: an English voice with the Polish pronunciation."
    "(Windows Settings > Time & language > Speech > Manage voices > Add voices > Polski;"
    " wait for the download to finish, sign out and in again if it isn't listed above.)"
    $fmt = New-Object System.Speech.AudioFormat.SpeechAudioFormatInfo(16000, [System.Speech.AudioFormat.AudioBitsPerSample]::Sixteen, [System.Speech.AudioFormat.AudioChannel]::Mono)
    foreach ($p in $prompts) {
        $s = New-Object System.Speech.Synthesis.SpeechSynthesizer
        $s.SelectVoice("Microsoft Zira Desktop")
        $pb = New-Object System.Speech.Synthesis.PromptBuilder
        # word by word; words past the IPA ones (the name Pete) as English
        $words = $p[1] -split ' '; $ipa = $p[2] -split ' '
        for ($i = 0; $i -lt $words.Count; $i++) {
            if ($i -lt $ipa.Count) { $pb.AppendTextWithPronunciation($words[$i], $ipa[$i]) } else { $pb.AppendText($words[$i]) }
        }
        $ms = New-Object System.IO.MemoryStream
        $s.SetOutputToAudioStream($ms, $fmt); $s.Speak($pb); $s.Dispose()
        $raw = $ms.ToArray(); $v = New-Object 'int16[]' ($raw.Length / 2); [Buffer]::BlockCopy($raw, 0, $v, 0, $raw.Length)
        Save-Trimmed $v 16000 (Join-Path $here "$($p[0]).wav")
    }
}
