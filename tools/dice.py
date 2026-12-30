"""Random choices for the tools that make programs at random."""

import random


class Dice:
    """Python keeps only the numbers of `random` the same in all its versions, so everything else is made from them here."""

    def __init__(self, seed):
        self.random = random.Random(seed).random

    def randrange(self, count):
        return int(self.random() * count)

    def randint(self, low, high):
        return low + self.randrange(high - low + 1)

    def choice(self, options):
        return options[self.randrange(len(options))]

    def sample(self, options, count):
        left = list(options)
        return [left.pop(self.randrange(len(left))) for _ in range(count)]

    def shuffled(self, options):
        return self.sample(options, len(options))
