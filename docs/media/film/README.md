# The Veyl film

`film.html` is the whole film as one web page: `render(t)` draws the moment `t`, from real
recordings and screenshots of Veyl. `render.mjs` saves every frame through headless Chrome
(started with `--remote-debugging-port=9333`), `music.py` writes the ffmpeg command for the
music. The recordings themselves (`a-agent.webm` and the others) are not kept here.
