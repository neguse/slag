import things;
import asking;

// The module `fitting` makes the type fit, and only the module `asking` has imported it.
int fails(Thing thing) { return ask(thing) + thing.value(); }
int works(Thing thing) { return through(thing); }
