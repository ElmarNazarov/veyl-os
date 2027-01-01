# Writes music.sh: an ffmpeg command that synthesises a calm 58 s ambient track.
chords = [  # pad notes (Hz), bell notes (Hz)
  ([130.81, 196.00, 246.94, 293.66, 329.63], [523.25, 659.25, 783.99, 987.77]),   # Cmaj9
  ([110.00, 164.81, 196.00, 246.94, 261.63], [440.00, 523.25, 659.25, 783.99]),   # Am9
  ([87.31, 130.81, 164.81, 196.00, 220.00], [349.23, 440.00, 523.25, 659.25]),    # Fmaj9
  ([98.00, 146.83, 196.00, 261.63, 293.66], [392.00, 587.33, 783.99, 880.00]),    # Gsus
]
seg, total = 7.25, 58
inputs, filters, labels = [], [], []
for i in range(8):
    pad, bell = chords[i % 4]
    start = i * seg
    pe = "+".join(f"(sin(2*PI*{f}*t)+0.6*sin(2*PI*{f*1.004:.3f}*t)+0.12*sin(4*PI*{f}*t))" for f in pad)
    inputs.append(f'-f lavfi -i "aevalsrc=0.035*({pe}):s=48000:d={seg+3}"')
    k = "mod(floor(t/0.906),4)"
    F = f"if(eq({k},0),{bell[0]},if(eq({k},1),{bell[2]},if(eq({k},2),{bell[1]},{bell[3]})))"
    be = f"0.05*sin(2*PI*{F}*t)*exp(-2.6*mod(t,0.906))*(1-exp(-60*mod(t,0.906)))"
    bell_on = 0 if i == 0 else 1
    be = be.replace(",", "\\\\,"); inputs.append(f'-f lavfi -i "aevalsrc={be}*{bell_on}:s=48000:d={seg}"')
    a, b = len(inputs) - 2, len(inputs) - 1
    ms = int(start * 1000)
    filters.append(f"[{a}]afade=t=in:d=2.2,afade=t=out:st={seg}:d=3,adelay={ms}|{ms}[p{i}]")
    filters.append(f"[{b}]afade=t=in:d=0.3,afade=t=out:st={seg-1}:d=1,adelay={ms}|{ms}[b{i}]")
    labels += [f"[p{i}]", f"[b{i}]"]
mix = "".join(labels) + f"amix=inputs={len(labels)}:normalize=0,lowpass=f=4200,aecho=0.8:0.6:90|170|310:0.32|0.22|0.12," \
      f"afade=t=in:d=1.5,afade=t=out:st={total-3.5}:d=3.5,atrim=0:{total},loudnorm=I=-18:TP=-2[out]"
cmd = "ffmpeg -v error -y " + " ".join(inputs) + ' -filter_complex "' + ";".join(filters + [mix]) + '" -map "[out]" -ac 2 -c:a pcm_s16le /p/music.wav'
open("/var/tmp/veyl-demo/promo/music.sh", "w").write(cmd + "\n")
