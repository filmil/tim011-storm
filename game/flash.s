; SPDX-License-Identifier: Apache-2.0
;
; Lightning. A flash shows the whole view at once; the picture then fades
; to black in three dithered steps. Each step paints a few tile rows a
; frame, with two OUTI a tile row, and skips open air, which is black in
; every step. While the picture is on the screen the camera holds still,
; and the places the light leaves get the picture back instead of black.

	.module flash
	.hd64
	.include "world.inc"

	.globl	tile_at
	.globl	theme_at
	.globl	tile_row_fetch
	.globl	is_solid
	.globl	gfx_base
	.globl	cam_x
	.globl	cam_bx
	.globl	cam_y
	.globl	hero_x
	.globl	hero_y
	.globl	rand
	.globl	out_span
	.globl	redraw
	.globl	index_a
	.globl	sound_thunder

	.globl	flash_init
	.globl	flash_update
	.globl	flash_on
	.globl	flash_span
	.globl	countdown

VIEW_ROWS = 232
TROWS = 30			; tile rows in the view, with a partial one
TCOLS = 65			; tile columns, with a partial one
AIR = 0xff			; a tile drawn black in every step
ROWS_A_FRAME = 5		; tile rows painted in a frame
HOLD = 20			; frames the full picture stays
STEP_WAIT = 6			; frames between the steps

	.area	_DATA
flash_on:	.ds	1
step:		.ds	1		; 0 full, 1 dim, 2 dithered, 3 black
timer:		.ds	1
next_row:	.ds	1		; the next tile row to paint in this step
countdown:	.ds	2		; frames to the next flash
tx0:		.ds	2		; the tile at the top left of the view
ty0:		.ds	2
set_base:	.ds	2		; the pictures of this step, on a page boundary
zero16:		.ds	2		; a black picture
black:		.ds	1		; the step is black
paint_rows:	.ds	1
tile_row:	.ds	1		; the tile row being painted
srow:		.ds	2		; its screen row (may be negative)
r_first:	.ds	1		; the rows of the tile inside the view
r_count:	.ds	1

	.area	_BUFFERS
; The picture of each tile in the view: theme * 32 + picture, or AIR.
view:		.ds	TROWS * TCOLS
zero_blk:	.ds	32		; 16 black bytes on a 16-byte boundary in it
rowbuf:		.ds	64
vf_above:	.ds	TCOLS
vf_kinds:	.ds	TCOLS

	.area	_CODE

flash_init:
	ld	hl,#zero_blk + 15
	ld	a,l
	and	#0xf0
	ld	l,a
	ld	(zero16),hl
	xor	a
	ld	(flash_on),a
	; fall through
next_flash:
	; Frames to the next flash: 150 to 405.
	call	rand
	ld	l,a
	ld	h,#0
	ld	de,#150
	add	hl,de
	ld	(countdown),hl
	ret

flash_update:
	ld	a,(flash_on)
	or	a
	jr	nz,fu_on
	ld	hl,(countdown)
	dec	hl
	ld	(countdown),hl
	ld	a,h
	or	l
	ret	nz
	; A flash.
	call	sound_thunder
	call	view_fill
	xor	a
	ld	(step),a
	call	make_set
	ld	a,#1
	ld	(flash_on),a
	xor	a
	ld	(next_row),a
	ld	a,#TROWS
	call	paint
	ld	a,#HOLD
	ld	(timer),a
	ret
fu_on:
	; When the hero walks out of the view, the picture goes at once.
	call	hero_far
	jr	c,fu_end
	ld	a,(timer)
	or	a
	jr	z,1$
	dec	a
	ld	(timer),a
	ret
1$:	ld	a,(next_row)
	or	a
	jr	nz,2$
	; A new step.
	ld	a,(step)
	inc	a
	ld	(step),a
	call	make_set
2$:	ld	a,#ROWS_A_FRAME
	call	paint
	ld	a,(next_row)
	or	a
	ret	nz
	; The step is done.
	ld	a,#STEP_WAIT
	ld	(timer),a
	ld	a,(step)
	cp	#3
	ret	nz
	xor	a
	ld	(flash_on),a
	jp	next_flash
fu_end:
	ld	a,#3
	ld	(step),a
	call	make_set
	xor	a
	ld	(next_row),a
	ld	a,#TROWS
	call	paint
	xor	a
	ld	(flash_on),a
	jp	next_flash

; Carry set when the hero is at the edge of the screen: the camera holds
; still while the picture is up, and cannot follow. At the edges of the
; world the camera could not move anyway, but the hero may still leave.
hero_far:
	ld	hl,(hero_x)
	ld	de,(cam_x)
	or	a
	sbc	hl,de
	ret	c
	ld	de,#8
	sbc	hl,de
	ret	c
	ld	de,#512 - 8 - 8 - 4
	sbc	hl,de
	ccf
	ret	c
	ld	hl,(hero_y)
	ld	de,(cam_y)
	or	a
	sbc	hl,de
	ret	c
	ld	de,#8
	sbc	hl,de
	ret	c
	ld	de,#VIEW_ROWS - 8 - 8 - 4	; the hero is 8 rows high
	sbc	hl,de
	ccf
	ret

; Notes the picture of every tile in the view: theme * 32 + the kind, or
; the kind + 16 for a solid tile under open air; AIR for open air. A row
; of kinds at a time, with tile_row_fetch.
view_fill:
	ld	hl,(cam_bx)
	srl	h
	rr	l
	ld	(tx0),hl
	ld	hl,(cam_y)
	srl	h
	rr	l
	srl	h
	rr	l
	srl	h
	rr	l
	ld	(ty0),hl
	; The row above the view, for the edges on top of floors.
	ex	de,hl
	dec	de
	ld	hl,(tx0)
	ld	ix,#vf_above
	ld	b,#TCOLS
	call	tile_row_fetch
	inc	de
	ld	hl,#view
	ld	(vf_dest),hl
	ld	b,#TROWS
vf_row:
	push	bc
	ld	hl,(tx0)
	call	theme_at		; one theme for the row is enough
	add	a,a
	add	a,a
	add	a,a
	add	a,a
	add	a,a
	ld	(vf_theme),a
	ld	hl,(tx0)
	ld	ix,#vf_kinds
	ld	b,#TCOLS
	call	tile_row_fetch
	push	de
	ld	hl,#vf_above
	ld	de,#vf_kinds
	ld	iy,(vf_dest)
	ld	b,#TCOLS
vf_col:
	ld	a,(de)			; the kind
	ld	c,(hl)			; the kind above
	ld	(hl),a			; the kind above in the next row
	or	a
	jr	nz,1$
	ld	a,#AIR
	jr	3$
1$:	push	bc
	ld	b,a
	ld	a,c
	cp	#T_WALL			; wall on another kind: an edge
	jr	nz,4$
	cp	b
	jr	nz,5$
4$:	call	is_solid
	ld	a,b
	jr	nz,2$			; solid above: no edge
5$:	ld	a,b
	call	is_solid
	ld	a,b
	jr	z,2$
	add	a,#16
2$:	pop	bc
	push	hl
	ld	hl,#vf_theme
	add	a,(hl)
	pop	hl
3$:	ld	0(iy),a
	inc	iy
	inc	hl
	inc	de
	djnz	vf_col
	ld	(vf_dest),iy
	pop	de
	inc	de
	pop	bc
	djnz	vf_row
	ret

	.area	_DATA
vf_theme:	.ds	1
vf_dest:	.ds	2
ms_even:	.ds	1
ms_odd:		.ds	1
	.area	_CODE

; The pictures of the current step: the full, dim and outer ring sets of
; the light (render.s) are the full, dim and dithered steps; the last step
; is black.
make_set:
	ld	a,(step)
	ld	hl,#step_pages
	call	index_a
	ld	a,(gfx_base + 1)
	add	a,(hl)
	ld	(set_base + 1),a
	xor	a
	ld	(set_base),a
	ld	a,(step)
	cp	#3
	ld	a,#0
	jr	nz,1$
	inc	a
1$:	ld	(black),a
	ret

step_pages:
	.db	0, 8, 16, 0

; Paints A tile rows of the view from next_row with the pictures of this
; step. next_row goes back to 0 after the last row.
paint:
	ld	(paint_rows),a
	ld	a,#1
	ld	(redraw),a		; the light is drawn again over the picture
pt_row:
	ld	a,(next_row)
	ld	(tile_row),a
	; Its screen row: (ty0 + row) * 8 - cam_y.
	ld	l,a
	ld	h,#0
	ld	de,(ty0)
	add	hl,de
	add	hl,hl
	add	hl,hl
	add	hl,hl
	ld	de,(cam_y)
	or	a
	sbc	hl,de
	ld	(srow),hl
	; The rows of the tile inside the view.
	xor	a
	ld	(r_first),a
	ld	a,#8
	ld	(r_count),a
	bit	7,h
	jr	z,1$
	ld	a,l
	neg
	ld	(r_first),a		; the top rows are above the view
	ld	b,a
	ld	a,#8
	sub	b
	ld	(r_count),a
	jr	2$
1$:	ld	a,h
	or	a
	jr	nz,pt_next		; below the view
	ld	a,l
	cp	#VIEW_ROWS
	jr	nc,pt_next
	add	a,#8
	cp	#VIEW_ROWS + 1
	jr	c,2$
	ld	a,#VIEW_ROWS
	sub	l
	ld	(r_count),a
2$:	call	paint_tile_row
pt_next:
	ld	a,(next_row)
	inc	a
	cp	#TROWS
	jr	c,3$
	xor	a
	ld	(next_row),a
	ret
3$:	ld	(next_row),a
	ld	a,(paint_rows)
	dec	a
	ld	(paint_rows),a
	jr	nz,pt_row
	ret

; Paints the tiles of tile_row, rows r_first .. r_first + r_count - 1 of
; each tile.
paint_tile_row:
	ld	a,(tile_row)
	ld	e,a
	ld	d,#0
	ld	hl,#0
	ld	b,#TCOLS
1$:	add	hl,de			; tile_row * TCOLS
	djnz	1$
	ld	de,#view
	add	hl,de
	ld	(ptr_view),hl
	; The screen column of the first tile: tx0 * 2 - cam_bx, 0 or -1.
	ld	a,(cam_bx)
	and	#1
	neg
	ld	(ptr_col),a
	ld	b,#TCOLS
ptr_tile:
	push	bc
	ld	hl,(ptr_view)
	ld	a,(hl)
	inc	hl
	ld	(ptr_view),hl
	cp	#AIR
	jr	z,ptr_next
	; The picture: set_base + A * 16 + r_first * 2 + 1, the right byte
	; of its first row. The rows are the left byte first, for OUTD.
	ld	l,a
	ld	h,#0
	add	hl,hl
	add	hl,hl
	add	hl,hl
	add	hl,hl
	ld	a,(set_base + 1)
	add	a,h
	ld	h,a
	ld	a,(black)
	or	a
	jr	z,2$
	ld	hl,(zero16)
2$:	ld	a,(r_first)
	add	a,a
	inc	a
	add	a,l
	ld	l,a
	; The first screen row.
	ld	a,(srow)
	ld	c,a
	ld	a,(r_first)
	add	a,c
	ld	c,a
	ld	a,(r_count)
	ld	d,a
	ld	a,(ptr_col)
	cp	#0xff
	jr	z,ptr_left_cut
	cp	#127
	jr	z,ptr_right_cut
	add	a,#0x82
	ld	e,a			; B before the two OUTD
1$:	ld	b,e
	outd
	outd
	ld	a,l
	add	a,#4			; the right byte of the next row
	ld	l,a
	inc	c
	dec	d
	jr	nz,1$
	jr	ptr_next
ptr_left_cut:
	; Only the right byte, in column 0.
1$:	ld	b,#0x81
	outd
	ld	a,l
	add	a,#3
	ld	l,a
	inc	c
	dec	d
	jr	nz,1$
	jr	ptr_next
ptr_right_cut:
	; Only the left byte, in column 127.
	dec	hl
1$:	ld	b,#0x80 + 128
	outd
	ld	a,l
	add	a,#3
	ld	l,a
	inc	c
	dec	d
	jr	nz,1$
ptr_next:
	ld	a,(ptr_col)
	add	a,#2
	ld	(ptr_col),a
	pop	bc
	cp	#128
	ret	nc			; past the right edge (and not -1 + 2)
	djnz	ptr_tile
	ret

	.area	_DATA
ptr_view:	.ds	2
ptr_col:	.ds	1
	.area	_CODE

; Puts the picture back in columns D .. E of screen row C. Keeps C.
flash_span:
	push	bc
	push	de
	; The row of the tile in the view and the row in the picture.
	ld	l,c
	ld	h,#0
	ld	de,(cam_y)
	add	hl,de
	ld	a,l
	and	#7
	add	a,a
	ld	(fs_fy2),a
	srl	h
	rr	l
	srl	h
	rr	l
	srl	h
	rr	l
	ld	de,(ty0)
	or	a
	sbc	hl,de
	ld	a,l			; the tile row in the view
	ld	e,a
	ld	d,#0
	ld	hl,#0
	ld	b,#TCOLS
1$:	add	hl,de
	djnz	1$
	ld	de,#view
	add	hl,de
	ld	(fs_view),hl
	pop	de
	push	de
	; Column D of the screen is byte cam_bx + D of the world; its tile in
	; the view is (cam_bx & 1 + D) / 2.
	ld	a,(cam_bx)
	and	#1
	add	a,d
	ld	c,a			; C = view byte column
	ld	a,e
	sub	d
	inc	a
	ld	b,a			; bytes
	ld	ix,#rowbuf
fs_byte:
	push	bc
	ld	a,c
	srl	a
	ld	hl,(fs_view)
	call	index_a
	ld	a,(hl)
	cp	#AIR
	jr	z,11$
	ld	l,a
	ld	a,(black)
	or	a
	ld	a,l
	jr	z,1$
11$:	xor	a
	jr	2$
1$:	ld	l,a
	ld	h,#0
	add	hl,hl
	add	hl,hl
	add	hl,hl
	add	hl,hl
	ld	a,(set_base + 1)
	add	a,h
	ld	h,a
	ld	a,(fs_fy2)
	add	a,l
	ld	l,a
	; The right byte of a tile is second.
	bit	0,c
	jr	z,3$
	inc	hl
3$:	ld	a,(hl)
2$:	ld	0(ix),a
	inc	ix
	pop	bc
	inc	c
	djnz	fs_byte
	dec	ix
	push	ix
	pop	hl			; the byte of column E
	pop	de
	pop	bc
	jp	out_span

	.area	_DATA
fs_fy2:		.ds	1
fs_view:	.ds	2
	.area	_CODE
