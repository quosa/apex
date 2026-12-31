import { type CarView, type Game, readCars, type Seed, type Sim } from "./sim";

/** An opponent as a ghost: on the same track at the same time, but nothing to bump into. */
export class Ghost {
  now: CarView;
  before: CarView;
  /** Ticks between the two cars. Positive while the player is ahead. */
  gap = 0;
  private game: Game;
  /** Metres driven by each car after every tick. */
  private mine = [0];
  private yours = [0];
  /** The tick at which the car ahead was where the one behind is now. */
  private passed = { mine: 0, yours: 0 };

  constructor(
    sim: Sim,
    seed: Seed,
    /** Sets the controls of the car, before every tick. */
    private drive: (game: Game) => void,
  ) {
    this.game = sim.newGame(seed);
    this.now = this.before = readCars(this.game)[0]!;
  }

  /** Goes on by one tick. `distance` is how far the player has driven. */
  tick(distance: number) {
    this.drive(this.game);
    this.game.tick();
    this.before = this.now;
    this.now = readCars(this.game)[0]!;

    const { mine, yours, passed } = this;
    const own = this.game.distance();
    mine.push(own);
    yours.push(distance);
    const last = mine.length - 1;
    while (passed.mine < last && mine[passed.mine + 1]! <= distance) passed.mine++;
    while (passed.yours < last && yours[passed.yours + 1]! <= own) passed.yours++;
    this.gap = distance >= own ? last - passed.yours : passed.mine - last;
  }

  free() {
    this.game.free();
  }
}
