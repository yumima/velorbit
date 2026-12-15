class_name CardMaps
extends Node
## Draws the map pictures the course cards lack (R408): the Public library's routes come
## without one, and courses prepared before have one in black and greys. The core makes the map
## ([method OrqwaApp.want_card_map]); it is drawn here once and kept.

## The picture `png` of the card `id`, a course's path or a library route's id, is drawn and kept.
signal drawn(id: String, png: PackedByteArray)

var _orqwa: OrqwaApp


func bind(orqwa: OrqwaApp) -> void:
	_orqwa = orqwa
	_orqwa.card_map_ready.connect(_on_ready)


## Asks for the map of `card` (`OrqwaApp.courses()` or `route_library()`) if it needs one; the
## core leaves out what has its picture or no place on the map.
func want(card: Dictionary) -> void:
	# Nothing to draw with: the map would be made for nothing.
	if DisplayServer.get_name() == "headless":
		return
	var id: String = card["path"]
	_orqwa.want_card_map(id)


func _on_ready(id: String) -> void:
	var made: Dictionary = _orqwa.take_card_map(id)
	if made.is_empty():
		return
	var map: Dictionary = made["map"]
	var track: PackedVector2Array = made["track"]
	var profile: PackedVector2Array = made["profile"]
	var png: PackedByteArray = await MapPreview.capture(
		get_tree(), map, track, true, PathCard.grade_colors(track, profile)
	)
	if png.is_empty():
		return
	if id.is_absolute_path():
		# Prepared again or deleted meanwhile: it has its picture, or needs none.
		if not FileAccess.file_exists(id) or not _orqwa.course_preview_outdated(id):
			return
		_orqwa.set_course_preview(id, png)
	else:
		_orqwa.set_library_picture(id, png)
	drawn.emit(id, png)
