# Makes the quiz's recordings with Windows' own speech voice (Microsoft Zira,
# or the default voice when Zira isn't there), one WAV per prompt, named
# p<page>-<number>-<what>.wav: page 0 is SAY n, page 1 is SAY n, 1 (see
# quiz.bas). Change a line's words and run it again to re-record, then run
#   cargo run --release --example quiz_voice
# to put them in quiz-voice.bin. Or record your own WAVs under the same names.
#
#   powershell -ExecutionPolicy Bypass -File examples\quiz-voice\record.ps1

$prompts = @(
    @("p0-00-welcome",   "Welcome to the payphone quiz! Five questions for twenty-five cents. Please deposit a quarter."),
    @("p0-01-deposit",   "Please deposit twenty-five cents to play."),
    @("p0-02-howto",     "Thank you! Answer each question with one, two, or three."),
    @("p0-03-right",     "That's right!"),
    @("p0-04-wrong",     "Sorry. The answer was"),
    @("p0-05-yougot",    "You got"),
    @("p0-06-zero",      "zero"),
    @("p0-07-one",       "one"),
    @("p0-08-two",       "two"),
    @("p0-09-three",     "three"),
    @("p0-10-four",      "four"),
    @("p0-11-five",      "five"),
    @("p0-12-outoffive", "out of five."),
    @("p0-13-perfect",   "A perfect score! Well done!"),
    @("p0-14-nice",      "Nice work!"),
    @("p0-15-better",    "Better luck next time!"),
    @("p0-16-goodbye",   "Thanks for playing. Goodbye!"),
    @("p0-17-press",     "Please press one, two, or three."),
    @("p1-00-planet",    "Question one. The largest planet? One: Mars. Two: Jupiter. Three: Venus."),
    @("p1-01-spider",    "Question two. How many legs has a spider? One: six. Two: eight. Three: ten."),
    @("p1-02-bees",      "Question three. What do bees make? One: honey. Two: milk. Three: silk."),
    @("p1-03-star",      "Question four. The closest star to Earth? One: the North Star. Two: Sirius. Three: the Sun."),
    @("p1-04-minutes",   "Question five. Minutes in an hour? One: sixty. Two: a hundred. Three: thirty.")
)

Add-Type -AssemblyName System.Speech
$voice = New-Object System.Speech.Synthesis.SpeechSynthesizer
try { $voice.SelectVoice("Microsoft Zira Desktop") } catch { }
$voice.Rate = 1
$format = New-Object System.Speech.AudioFormat.SpeechAudioFormatInfo(22050, [System.Speech.AudioFormat.AudioBitsPerSample]::Sixteen, [System.Speech.AudioFormat.AudioChannel]::Mono)
foreach ($p in $prompts) {
    $file = Join-Path $PSScriptRoot ($p[0] + ".wav")
    $voice.SetOutputToWaveFile($file, $format)
    $voice.Speak($p[1])
    $voice.SetOutputToNull()
    Write-Output ("{0}: {1}" -f $p[0], $p[1])
}
$voice.Dispose()
