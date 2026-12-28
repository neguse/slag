import things;
import helping;
import apart;

// This file sees what the module `helping` adds to the type. The module `apart` has not imported it.
int works(Thing thing) { return thing.twice() + asks(thing); }
