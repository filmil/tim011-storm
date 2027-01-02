; SPDX-License-Identifier: Apache-2.0
;
; The map: the rooms that the hero has seen, and nothing of the others.

	.module map
	.hd64
	.include "world.inc"

	.globl	rooms
	.globl	room_here
	.globl	_room_edges
	.globl	_chunk_map
	.globl	_tmpl_meta
	.globl	_tmpl_glow
	.globl	text_page
	.globl	screen_clear
	.globl	key_wait

	.globl	map_show

MAP_COL = 16			; the screen column and row of the map
MAP_ROW = 13
SEEN = 0x55			; the levels of a room, and of the hero's room
HERE = 0xff

	.area	_DATA
mp_cx:		.ds	1
mp_cy:		.ds	1
mp_row:		.ds	1		; the screen row of the room
mp_level:	.ds	1
mp_edges:	.ds	1
mp_hall:	.ds	1

	.area	_CODE

; Shows the map and waits for a key.
map_show:
	call	screen_clear
	ld	hl,#map_text
	call	text_page
	ld	a,#SURFACE_ROW
	ld	(mp_cy),a
	ld	a,#MAP_ROW
	ld	(mp_row),a
mp_line:
	xor	a
	ld	(mp_cx),a
mp_room:
	call	room_draw
	ld	hl,#mp_cx
	inc	(hl)
	ld	a,(hl)
	cp	#WORLD_CW
	jr	nz,mp_room
	ld	a,(mp_row)
	add	a,#8
	ld	(mp_row),a
	ld	hl,#mp_cy
	inc	(hl)
	ld	a,(hl)
	cp	#WORLD_CH - 1		; the last row is rock
	jr	nz,mp_line
	call	key_wait
	jp	screen_clear

; Draws the room mp_cx, mp_cy, 16 pixels wide and 8 rows high: its walls are
; the black pixel on its right and the black row under it.
room_draw:
	ld	a,(mp_cy)
	ld	l,a
	ld	h,#0
	add	hl,hl
	add	hl,hl
	add	hl,hl
	add	hl,hl
	add	hl,hl
	ld	a,(mp_cx)
	ld	c,a
	ld	b,#0
	push	hl
	add	hl,bc
	ex	de,hl			; DE = the number of the room
	pop	hl
	add	hl,hl
	add	hl,bc
	ld	bc,#_chunk_map
	add	hl,bc
	ld	c,(hl)			; the template
	ld	hl,#rooms
	add	hl,de
	bit	7,(hl)
	ret	z			; not seen
	ld	a,(hl)
	ld	(mp_bits),a
	push	hl
	ld	hl,#_room_edges
	add	hl,de
	ld	a,(hl)
	ld	(mp_edges),a
	pop	hl
	ld	de,(room_here)
	or	a
	sbc	hl,de
	ld	a,#SEEN
	jr	nz,1$
	ld	a,#HERE
1$:	ld	(mp_level),a
	; The flags of the template, and its glow.
	ld	b,#0
	ld	hl,#_tmpl_glow
	add	hl,bc
	ld	a,(hl)
	ld	(mp_glow),a
	ld	h,b
	ld	l,c
	add	hl,hl
	add	hl,hl
	ld	bc,#_tmpl_meta + 3
	add	hl,bc
	ld	a,(hl)
	and	#F_HALL
	ld	(mp_hall),a
	; Seven rows of the room.
	ld	a,(mp_cx)
	add	a,a
	add	a,a
	add	a,#0x80 + MAP_COL
	ld	b,a
	ld	a,(mp_row)
	ld	c,a
	ld	a,(mp_level)
	ld	h,a
	ld	l,a			; the right byte: open, or with a wall
	ld	a,(mp_edges)
	and	#E_RIGHT
	jr	nz,2$
	ld	a,l
	and	#0x3f
	ld	l,a
2$:	ld	e,#7
3$:	out	(c),h
	inc	b
	out	(c),h
	inc	b
	out	(c),h
	inc	b
	out	(c),l
	dec	b
	dec	b
	dec	b
	inc	c
	dec	e
	jr	nz,3$
	; The row under it: open all along inside a hall, else at a ladder.
	ld	a,(mp_edges)
	and	#E_DOWN
	jr	z,5$
	ld	a,(mp_hall)
	or	a
	jr	z,4$
	out	(c),h
	inc	b
	out	(c),h
	inc	b
	out	(c),h
	inc	b
	out	(c),l
	dec	b
	dec	b
	dec	b
	jr	5$
4$:	inc	b
	out	(c),h
	dec	b
5$:	; A stone that is still there.
	ld	a,(mp_glow)
	cp	#NO_SPOT
	ret	z
	bit	7,a
	ret	z
	ld	a,(mp_bits)
	bit	6,a
	ret	nz
	ld	a,(mp_level)
	xor	#0xaa
	ld	h,a
	ld	a,c
	sub	#5
	ld	c,a
	inc	b
	ld	e,#3
6$:	out	(c),h
	inc	b
	out	(c),h
	dec	b
	inc	c
	dec	e
	jr	nz,6$
	ret

	.area	_DATA
mp_bits:	.ds	1
mp_glow:	.ds	1
	.area	_CODE

map_text:
	.db	1, 54
	.ascii	"THE WAY SO FAR"
	.db	0
	.db	248, 2
	.ascii	"BRIGHT: YOU. A BRIGHT SPOT: A STONE TO TAKE. PRESS A KEY."
	.db	0
	.db	0xff
