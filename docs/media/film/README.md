# The Veyl film

`film.html` is the whole film as one web page: `render(t)` draws the moment `t`, from real
recordings and screenshots of Veyl. `render.mjs` saves every frame through headless Chrome
(started with `--remote-debugging-port=9333`), `music.py` writes the ffmpeg command for the
music. The recordings themselves (`windows.webm` and the others) are not kept here; give
them a key frame every 10 frames (`-g 10`), or Chrome seeks to the wrong picture.

The film is H.264 with AAC, which every browser plays, with `+faststart` so that it starts
before it has fully loaded. The preview at the top of the readme is a short animated WebP.
