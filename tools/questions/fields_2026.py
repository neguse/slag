"""The questions of `fields` about interfaces in Slang 2026, where nothing says what an empty one does."""

from . import fields
from .fields import BATCH, NUMBERS, PRELUDE  # noqa: F401

OPTIONS = ("-std", "2026")


def questions():
    # A struct can no longer inherit from another one there, and a promise about its interfaces says nothing about the constructors.
    return (question for question in fields.questions() if "interface" in question[0] and "of the base" not in question[0] and "with a promise" not in question[0])
