class_name PlannedTime
extends RefCounted
## Words for when a planned group ride starts (R425), in this computer's own time zone as it is
## on that day.

const MINUTE: int = 60
const HOUR: int = 3600


## The start, e.g. "Sat 3 Oct 2026, 19:00"; empty for a time the system cannot tell.
static func date(unix_s: int) -> String:
	var local: Dictionary = OrqwaApp.local_time(unix_s)
	if local.is_empty():
		return ""
	# The same words as elsewhere, with the day's own offset rather than today's.
	var shown: int = int(Time.get_unix_time_from_datetime_dict(local))
	var bias_minutes: int = Time.get_time_zone_from_system().get("bias", 0)
	return UiTheme.date(shown - bias_minutes * MINUTE)


## The start's time of day, e.g. "19:00".
static func clock(unix_s: int) -> String:
	var local: Dictionary = OrqwaApp.local_time(unix_s)
	return "" if local.is_empty() else "%02d:%02d" % [local["hour"], local["minute"]]


## How long until the start, in the words a rider would use: minutes and hours on the day,
## then the days as the calendar counts them.
static func until(unix_s: int, left_s: float) -> String:
	var minutes: int = ceili(left_s / MINUTE)
	var days: int = _day(unix_s) - _day(unix_s - roundi(left_s))
	if days <= 0 or left_s < 6 * HOUR:
		if minutes < 60:
			return TranslationServer.translate("in %d min") % minutes
		var hours: int = floori(minutes / 60.0)
		return TranslationServer.translate("in %d h %d min") % [hours, minutes % 60]
	if days == 1:
		return TranslationServer.translate("tomorrow")
	return TranslationServer.translate("in %d days") % days


## A countdown, e.g. "14:59".
static func countdown(left_s: float) -> String:
	var left: int = ceili(left_s)
	return "%d:%02d" % [floori(left / 60.0), left % 60]


static func _day(unix_s: int) -> int:
	var local: Dictionary = OrqwaApp.local_time(unix_s)
	if local.is_empty():
		return 0
	return floori(Time.get_unix_time_from_datetime_dict(local) / 86400.0)
