// The audio thread: the app's sound engine in WebAssembly, asked for 128 samples at a time.
const FRAMES = 128;
const REPORT_EVERY = 6;
const GUITAR_RINGS = 9;

class GuitarProcessor extends AudioWorkletProcessor {
  constructor({ processorOptions }) {
    super();
    this.engine = new WebAssembly.Instance(new WebAssembly.Module(processorOptions.wasm), {}).exports;
    this.engine.__wasm_call_ctors?.();
    this.player = this.engine.web_player_new(sampleRate);
    this.engine.web_guitar_new(this.player, 0);
    this.block = this.engine.blood_alloc(FRAMES * 8, 16) >>> 0;
    this.song = null;
    this.guitarUntil = 0;
    this.blocks = 0;
    this.port.onmessage = ({ data }) => this[data.do](data);
  }

  bytes(bytes, use) {
    const pointer = this.engine.blood_alloc(bytes.length, 16) >>> 0;
    new Uint8Array(this.engine.memory.buffer, pointer, bytes.length).set(bytes);
    use(pointer, bytes.length);
    this.engine.blood_free(pointer, bytes.length);
  }

  play({ song, token, from, loop }) {
    this.bytes(song, (p, n) => {
      const length = this.engine.web_player_load(this.player, p, n, 0);
      this.engine.web_player_restart(this.player, from);
      this.song = { token, length, loop };
    });
  }

  /** An edited song goes on where the one before it sounds. */
  swap({ song, token }) {
    if (this.song?.token !== token) return;
    this.bytes(song, (p, n) => {
      this.song.length = this.engine.web_player_load(this.player, p, n, 1);
    });
  }

  stop() {
    this.song = null;
  }

  listen({ code }) {
    this.engine.web_player_listen(this.player, code);
  }

  pick({ string, pitch, velocity, mute }) {
    this.engine.web_guitar_pick(this.player, string - 1, pitch, velocity, mute);
    this.guitarUntil = currentTime + GUITAR_RINGS;
  }

  bend({ string, semitones, over }) {
    this.engine.web_guitar_bend(this.player, string - 1, semitones, over);
  }

  add(output, render) {
    render(this.player, this.block, FRAMES * 2);
    const samples = new Float32Array(this.engine.memory.buffer, this.block, FRAMES * 2);
    for (let i = 0; i < FRAMES; i++) {
      output[0][i] += samples[2 * i];
      output[1][i] += samples[2 * i + 1];
    }
  }

  process(_inputs, [output]) {
    if (this.song) {
      this.add(output, this.engine.web_player_render);
      this.follow();
    }
    if (currentTime < this.guitarUntil) this.add(output, this.engine.web_guitar_render);
    return true;
  }

  follow() {
    const { token, length, loop } = this.song;
    const seconds = this.engine.web_player_position(this.player);
    if (loop && seconds >= length) {
      this.engine.web_player_restart(this.player, 0);
    } else if (this.engine.web_player_is_finished(this.player) || seconds > length + 6) {
      this.port.postMessage({ token, ended: true });
      this.song = null;
      return;
    }
    if (this.blocks++ % REPORT_EVERY === 0) this.port.postMessage({ token, seconds, time: currentTime });
  }
}

registerProcessor('tabslinger-guitar', GuitarProcessor);
