/** Plays a score's song and moves its playhead. `button` shows whether it does. */
export class ScorePlayer {
  #token = null;

  constructor(sound, score, { button, onStop } = {}) {
    Object.assign(this, { sound, score, button, onStop });
  }

  get playing() {
    return this.#token !== null;
  }

  /** `offset` is where the song starts on the page, for one that is a part of it. */
  async play(song, { loop = false, offset = 0, from = 0 } = {}) {
    this.stop();
    this.#show(true);
    const token = await this.sound.play(song, { loop, from, onEnd: () => this.#ended(token) });
    this.#token = token;
    const follow = () => {
      if (this.#token !== token) return;
      const seconds = this.sound.position(token);
      if (seconds !== null) this.score.follow(seconds + offset);
      requestAnimationFrame(follow);
    };
    follow();
  }

  /** The song was edited while it plays. */
  swap(song) {
    if (this.playing) this.sound.swap(this.#token, song);
  }

  stop() {
    if (this.playing) this.sound.stop(this.#token);
  }

  #ended(token) {
    if (token !== this.#token) return;
    this.#token = null;
    this.score.follow(null);
    this.#show(false);
    this.onStop?.();
  }

  #show(playing) {
    if (!this.button) return;
    this.button.setAttribute('aria-pressed', playing);
    this.button.querySelector('[data-word]').textContent = playing ? 'Stop' : 'Play';
  }
}
