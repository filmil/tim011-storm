; SPDX-License-Identifier: Apache-2.0
;
; What glows in the dark: the torches on the walls of the rooms that the
; hero has seen, and the thunder stones not taken yet. They show on the
; whole screen, outside the light of the hero too.
;
; A list holds the places of those on the screen. It is made anew when the
; camera moves or a room changes.

	.module glow
	.hd64
	.include "world.inc"

	.globl	_chunk_map
	.globl	_tmpl_glow
	.globl	rooms
	.globl	gfx_base
	.globl	cam_x
	.globl	cam_y
	.globl	win_cc
	.globl	win_cr

	.globl	glow_dirty
	.globl	glow_reset
	.globl	glow_move
	.globl	glow_paint
	.globl	glow_n
	.globl	glow_list

GLOW_MAX = 45			; 9 by 5 chunks touch the screen
VIEW_ROWS = 232
GLOW_STONE = 0x80		; in _tmpl_glow: a stone, not a torch

	.area	_DATA
glow_dirty:	.ds	1		; set when a room has changed
glow_n:		.ds	1		; entries in the list
glow_cx:	.ds	2		; the camera of the list
glow_cy:	.ds	2
gb_cx:		.ds	1		; the chunk looked at
gb_cy:		.ds	1
gb_left:	.ds	1
gb_rows:	.ds	1
gb_x0:		.ds	2		; the screen place of the chunk's corner
gb_y0:		.ds	2

	.area	_BUFFERS
; Each: the screen column (byte), the row, and the kind of tile.
glow_list:	.ds	GLOW_MAX * 3

	.area	_CODE

; Forgets the list: the screen was cleared.
glow_reset:
	xor	a
	ld	(glow_n),a
	inc	a
	ld	(glow_dirty),a
	ret

; Before the light is drawn: when the camera has moved, wipes what glows
; from its old places, and makes the list anew.
glow_move:
	ld	hl,(cam_x)
	ld	de,(glow_cx)
	or	a
	sbc	hl,de
	jr	nz,1$
	ld	hl,(cam_y)
	ld	de,(glow_cy)
	or	a
	sbc	hl,de
	jr	nz,1$
	ld	a,(glow_dirty)
	or	a
	ret	z
	jr	glow_build		; what goes now is a stone in the light
1$:	; Black over the old places.
	ld	a,(glow_n)
	or	a
	jr	z,glow_build
	ld	hl,#glow_list
	ld	d,a
2$:	ld	a,(hl)
	add	a,#0x80
	ld	b,a
	inc	hl
	ld	c,(hl)
	inc	hl
	inc	hl
	ld	e,#8
	xor	a
3$:	out	(c),a
	inc	b
	out	(c),a
	dec	b
	inc	c
	dec	e
	jr	nz,3$
	dec	d
	jr	nz,2$
	; fall through

glow_build:
	xor	a
	ld	(glow_dirty),a
	ld	(glow_n),a
	ld	hl,(cam_x)
	ld	(glow_cx),hl
	; The first chunk column: cam_x / 64, and its place on the screen.
	call	chunk_of
	ld	(gb_cx),a
	ld	(gb_x0),hl
	ld	hl,(cam_y)
	ld	(glow_cy),hl
	call	chunk_of
	ld	(gb_cy),a
	ld	(gb_y0),hl
	ld	iy,#glow_list
	ld	a,#5
	ld	(gb_rows),a
gb_row:
	ld	a,(gb_cy)
	cp	#WORLD_CH
	ret	nc
	; DE = the chunk in the map, 64 a row; HL = the room, 32 a row.
	ld	l,a
	ld	h,#0
	add	hl,hl
	add	hl,hl
	add	hl,hl
	add	hl,hl
	add	hl,hl			; * 32
	ld	a,(gb_cx)
	ld	c,a
	ld	b,#0
	push	hl
	add	hl,bc
	ld	de,#rooms
	add	hl,de
	ex	(sp),hl			; the room, kept on the stack
	add	hl,hl
	add	hl,bc
	ld	de,#_chunk_map
	add	hl,de
	ex	de,hl			; DE = the chunk
	pop	hl			; HL = the room
	ld	bc,(gb_x0)
	ld	a,#9
	ld	(gb_left),a
gb_chunk:
	push	hl
	push	de
	push	bc
	ld	c,(hl)			; the room's bits
	ld	a,(de)
	ld	hl,#_tmpl_glow
	add	a,l
	ld	l,a
	jr	nc,1$
	inc	h
1$:	ld	a,(hl)
	cp	#NO_SPOT
	jr	z,gb_next
	bit	7,a
	jr	z,2$
	bit	6,c
	jr	nz,gb_next		; the stone is taken
	ld	e,#T_STONE
	jr	3$
2$:	bit	7,c
	jr	z,gb_next		; the hero was not here yet
	ld	e,#T_TORCH
3$:	ld	d,a
	; The column: (x0 + (spot & 7) * 8) / 4, 0 .. 126.
	and	#7
	add	a,a
	add	a,a
	add	a,a
	pop	hl
	push	hl
	ld	c,a
	ld	b,#0
	add	hl,bc
	ld	a,h
	cp	#2
	jr	nc,gb_next		; off the screen, left or right
	srl	h
	rr	l
	srl	h
	rr	l
	ld	a,l
	cp	#127
	jr	nc,gb_next
	ld	0(iy),a
	; The row: y0 + (spot >> 3 & 7) * 8, 0 .. VIEW_ROWS - 8.
	ld	a,d
	and	#0x38
	ld	c,a
	ld	hl,(gb_y0)
	add	hl,bc
	ld	a,h
	or	a
	jr	nz,gb_next
	ld	a,l
	cp	#VIEW_ROWS - 8 + 1
	jr	nc,gb_next
	ld	1(iy),a
	ld	2(iy),e
	ld	de,#3
	add	iy,de
	ld	hl,#glow_n
	inc	(hl)
gb_next:
	pop	hl			; the next chunk is 64 pixels on
	ld	bc,#64
	add	hl,bc
	ld	b,h
	ld	c,l
	pop	de
	pop	hl
	inc	hl
	inc	de
	ld	a,(gb_left)
	dec	a
	ld	(gb_left),a
	jr	nz,gb_chunk
	ld	hl,(gb_y0)
	ld	de,#64
	add	hl,de
	ld	(gb_y0),hl
	ld	hl,#gb_cy
	inc	(hl)
	ld	hl,#gb_rows
	dec	(hl)
	jp	nz,gb_row
	ret

; A = HL / 64, HL = -(HL & 63): the chunk at camera place HL, and where its
; corner is on the screen.
chunk_of:
	ld	a,l
	and	#63
	ld	e,a
	add	hl,hl
	add	hl,hl
	ld	a,h
	ld	d,a
	xor	a
	sub	e
	ld	l,a
	sbc	a,a
	ld	h,a
	ld	a,d
	ret

; After the light is drawn: shows everything on the list.
glow_paint:
	ld	a,(glow_n)
	or	a
	ret	z
	ld	iy,#glow_list
gp_one:
	push	af
	; Not in the full light around the hero: render.s has drawn the tile
	; there already, and the hero and the enemies over it.
	ld	a,(win_cc)
	sub	0(iy)
	add	a,#5
	cp	#12			; from 6 columns left of it to 5 right
	jr	nc,2$
	ld	a,(win_cr)
	sub	1(iy)
	add	a,#9
	cp	#26			; and from 16 rows over it to 16 under
	jr	c,gp_next
2$:
	; The picture of its kind, in the full pictures of the first theme.
	ld	a,2(iy)
	add	a,a
	add	a,a
	add	a,a
	add	a,a
	ld	l,a
	ld	a,(gfx_base + 1)
	ld	h,a
	ld	a,0(iy)
	add	a,#0x80
	ld	b,a
	ld	c,1(iy)
	ld	d,#8
1$:	ld	a,(hl)
	out	(c),a
	inc	l
	inc	b
	ld	a,(hl)
	out	(c),a
	inc	l
	dec	b
	inc	c
	dec	d
	jr	nz,1$
gp_next:
	ld	de,#3
	add	iy,de
	pop	af
	dec	a
	jr	nz,gp_one
	ret
