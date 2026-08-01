from __future__ import annotations

import re
from typing import Any

from fourg_policy.models import Operator


def _coerce_numeric(value: Any) -> float | None:
    if value is None:
        return None
    if isinstance(value, (int, float)):
        return float(value)
    if isinstance(value, str) and value.strip():
        try:
            return float(value)
        except ValueError:
            return None
    return None


def _normalize(value: Any) -> Any:
    if isinstance(value, str):
        return value.lower()
    return value


def evaluate_condition(actual: Any, operator: Operator, expected: Any) -> bool:
    if operator == Operator.EXISTS:
        return actual is not None
    if operator == Operator.NOT_EXISTS:
        return actual is None
    if actual is None:
        return False

    if operator == Operator.EQ:
        return _normalize(actual) == _normalize(expected)
    if operator == Operator.NE:
        return _normalize(actual) != _normalize(expected)
    if operator == Operator.IN:
        if not isinstance(expected, (list, tuple, set)):
            return False
        normalized = {_normalize(item) for item in expected}
        return _normalize(actual) in normalized
    if operator == Operator.NOT_IN:
        if not isinstance(expected, (list, tuple, set)):
            return True
        normalized = {_normalize(item) for item in expected}
        return _normalize(actual) not in normalized
    if operator == Operator.MATCHES:
        if not isinstance(expected, str):
            return False
        return re.search(expected, str(actual), re.IGNORECASE) is not None
    if operator == Operator.BETWEEN:
        if not isinstance(expected, (list, tuple)) or len(expected) != 2:
            return False
        actual_num = _coerce_numeric(actual)
        low = _coerce_numeric(expected[0])
        high = _coerce_numeric(expected[1])
        if actual_num is None or low is None or high is None:
            return False
        return low <= actual_num <= high

    actual_num = _coerce_numeric(actual)
    expected_num = _coerce_numeric(expected)
    if actual_num is not None and expected_num is not None:
        if operator == Operator.GT:
            return actual_num > expected_num
        if operator == Operator.GTE:
            return actual_num >= expected_num
        if operator == Operator.LT:
            return actual_num < expected_num
        if operator == Operator.LTE:
            return actual_num <= expected_num

    return False
