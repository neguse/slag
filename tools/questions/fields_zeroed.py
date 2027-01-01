"""The same as `fields`, when the program asks for zeros."""

from . import fields
from .fields import BATCH, NUMBERS, PRELUDE  # noqa: F401

OPTIONS = ("-zero-initialize",)


def questions():
    # Zeros cannot take the place of a constructor that nobody may call, so both refuse all of these.
    return (question for question in fields.questions() if "private constructor" not in question[0])
