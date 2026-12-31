// What the page asks of the audio thread. One song sounds at a time; whoever starts one hears when it
// ends or gives way to another.
const encoder = new TextEncoder();
const FULL_VOLUME = 100;
const VOLUME_SECONDS = 0.02;

/** The gain at a volume from 0 to 100, on the curve of the app. */
export const gainOf = (volume) => (volume / FULL_VOLUME) ** 2;

export class Sound extends EventTarget {
  #wasm;
  #workletUrl;
  #starting;
  #node;
  #token = 0;
  #current = null;
  #gain;
  #volume = FULL_VOLUME;

  constructor(wasm, workletUrl) {
    super();
    this.#wasm = wasm;
    this.#workletUrl = workletUrl;
    this.on = false;
  }

  /** Browsers let sound start only from a press, so every caller is one. */
  async plugIn() {
    this.#starting ??= this.#start();
    await this.#starting;
    await this.context.resume();
    this.#turn(true);
  }

  async unplug() {
    this.stop();
    this.#turn(false);
    await this.context?.suspend();
  }

  #turn(on) {
    if (this.on === on) return;
    this.on = on;
    this.dispatchEvent(new Event('turn'));
  }

  async #start() {
    this.context = new AudioContext({ latencyHint: 'interactive' });
    await this.context.audioWorklet.addModule(this.#workletUrl);
    this.#node = new AudioWorkletNode(this.context, 'tabslinger-guitar', {
      numberOfInputs: 0,
      outputChannelCount: [2],
      processorOptions: { wasm: this.#wasm },
    });
    this.#node.port.onmessage = ({ data }) => this.#hear(data);
    this.analyser = new AnalyserNode(this.context, { fftSize: 2048, smoothingTimeConstant: 0 });
    this.#gain = new GainNode(this.context, { gain: gainOf(this.#volume) });
    // After the analyser, so that the wave on the page keeps its size.
    this.#node.connect(this.analyser).connect(this.#gain).connect(this.context.destination);
  }

  #hear({ token, seconds, time, ended }) {
    if (token !== this.#current?.token) return;
    if (ended) return this.#finish();
    this.#current.mark = { seconds, time };
  }

  #finish() {
    const { onEnd } = this.#current;
    this.#current = null;
    onEnd?.();
  }

  async play(song, { from = 0, loop = false, onEnd } = {}) {
    await this.plugIn();
    if (this.#current) this.#finish();
    const token = ++this.#token;
    this.#current = { token, onEnd, mark: null };
    this.#node.port.postMessage({ do: 'play', token, from, loop, song: encoder.encode(JSON.stringify(song)) });
    return token;
  }

  swap(token, song) {
    this.#node?.port.postMessage({ do: 'swap', token, song: encoder.encode(JSON.stringify(song)) });
  }

  stop(token = this.#current?.token) {
    if (!this.#current || token !== this.#current.token) return;
    this.#node.port.postMessage({ do: 'stop' });
    this.#finish();
  }

  /** Seconds into the song that `token` plays, as heard now; null before it sounds and after it. */
  position(token) {
    if (!this.#current?.mark || token !== this.#current.token) return null;
    const { seconds, time } = this.#current.mark;
    return Math.max(0, seconds + this.context.currentTime - time - (this.context.outputLatency || 0));
  }

  /** From 0 to 100, for all that sounds. */
  setVolume(volume) {
    this.#volume = volume;
    this.#gain?.gain.setTargetAtTime(gainOf(volume), this.context.currentTime, VOLUME_SECONDS);
  }

  /** Every song plays clean (0) or distorted (1) whatever is written, or as written (-1). */
  listen(code) {
    this.#node?.port.postMessage({ do: 'listen', code });
  }

  pick(string, pitch, velocity = 0.75, mute = 0) {
    if (this.on) this.#node.port.postMessage({ do: 'pick', string, pitch, velocity, mute });
  }

  bend(string, semitones, over = 0.03) {
    if (this.on) this.#node.port.postMessage({ do: 'bend', string, semitones, over });
  }
}
