; SPDX-License-Identifier: Apache-2.0
;
; Puts sprites on the screen over the light.
;
; A sprite is a width in bytes, a height in rows, and for each byte a mask
; and the pixels: the screen byte becomes (byte AND NOT mask) OR pixels.
; Sprites may stand at any pixel: shift tables move a byte by one, two or
; three pixels, into the byte and the next one.
;
; Several sprites can be in the light at once, each in a slot. Before the
; light is drawn, sprite_ready shifts a sprite into two small tables of its
; slot: the bits of the screen to keep (the sprite drawn over FFh), and its
; pixels (drawn over 00h). A page with a byte for each screen row has a bit
; for each slot with a sprite in that row. Right after each row of the
; light, spr_row reads the bytes under the sprites of that row back from the
; video memory and writes (byte AND keep) OR pixels: a sprite is off the
; screen only while its row is drawn. No sprite shows outside the light.

	.module sprites
	.hd64

	.globl	_sprite_table
	.globl	cam_x
	.globl	cam_y
	.globl	cur_hi
	.globl	draw_sprites_hook
	.globl	hero_x
	.globl	hero_y
	.globl	hero_sprite
	.globl	actors_draw

	.globl	sprites_init
	.globl	sprite_ready
	.globl	spr_row
	.globl	spr_rows_hi
	.globl	sp_slots

SP_STRIDE = 8			; bytes in a row of the tables
SP_MAX_ROWS = 16
SLOTS = 5			; the last is the hero, over the others
SLOT_BYTES = 10

; A slot: what its tables hold, and where the sprite is.
SP_PIC = 0			; the picture in the tables, FFh when none
SP_SHIFT = 1			; and its shift
SP_N = 2			; its rows
SP_BYTES = 3			; bytes in a row
SP_TOP = 4			; the screen row of its top
SP_COL = 5			; the screen column of its first byte
SP_LIVE = 6			; set when it is on the screen
SP_BIT = 7			; the bit of the slot
SP_TAB = 8			; its tables

	.area	_DATA
shift_base:	.ds	2		; the shift tables, on a page boundary
spr_rows_hi:	.ds	1		; the page of the slots in each screen row
spr_wb:		.ds	1
spr_shift:	.ds	1
sp_left:	.ds	1
sp_slots:	.ds	SLOTS * SLOT_BYTES

	.area	_BUFFERS
; For a shift of s pixels (1 .. 3): a page with (b << 2s) & FFh, and a page
; with b >> (8 - 2s).
shift_ram:	.ds	6 * 256 + 256
; The page of the slots in each row lies after the shift tables.
	.ds	256
; For each slot the bytes to keep, and the pixels 256 bytes on. Two slots
; share 512 bytes, 128 apart.
sp_keep:	.ds	SLOTS / 2 * 512 + 256 + SP_STRIDE * SP_MAX_ROWS

	.area	_CODE

sprites_init:
	ld	hl,#shift_ram + 255
	ld	l,#0
	ld	(shift_base),hl
	ld	c,#1			; the shift
si_shift:
	; Page "left": b << 2s.
	xor	a
	ld	l,a
si_left:
	ld	a,l
	ld	b,c
1$:	add	a,a
	add	a,a
	djnz	1$
	ld	(hl),a
	inc	l
	jr	nz,si_left
	inc	h
	; Page "carry": b >> (8 - 2s).
si_carry:
	ld	a,#4
	sub	c
	ld	b,a			; 4 - s pairs of bits
	ld	a,l
1$:	srl	a
	srl	a
	djnz	1$
	ld	(hl),a
	inc	l
	jr	nz,si_carry
	inc	h
	inc	c
	ld	a,c
	cp	#4
	jr	nz,si_shift
	ld	a,h
	ld	(spr_rows_hi),a
	; The slots: no picture in the tables yet.
	ld	iy,#sp_slots
	ld	hl,#sp_keep
	ld	c,#1
	ld	b,#SLOTS
si_slot:
	ld	SP_PIC(iy),#0xff
	ld	SP_BIT(iy),c
	ld	SP_TAB(iy),l
	ld	SP_TAB + 1(iy),h
	ld	de,#128
	sla	c
	bit	0,b			; 5, 3 and 1 to go: the first of two
	jr	nz,1$
	ld	de,#512 - 128
1$:	add	hl,de
	ld	de,#SLOT_BYTES
	add	iy,de
	djnz	si_slot
	ld	hl,#ready_all
	ld	(draw_sprites_hook),hl
	ret

; Makes the sprites ready to be drawn: the actors in the first slots, and
; the hero in the last.
ready_all:
	; Forget the rows of the last frame.
	ld	iy,#sp_slots
	ld	b,#SLOTS
ra_slot:
	ld	a,SP_LIVE(iy)
	or	a
	jr	z,2$
	ld	SP_LIVE(iy),#0
	ld	a,(spr_rows_hi)
	ld	h,a
	ld	l,SP_TOP(iy)
	ld	c,SP_N(iy)
	xor	a
1$:	ld	(hl),a
	inc	l
	dec	c
	jr	nz,1$
2$:	ld	de,#SLOT_BYTES
	add	iy,de
	djnz	ra_slot
	call	actors_draw
	ld	iy,#sp_slots + (SLOTS - 1) * SLOT_BYTES
	ld	hl,(hero_x)
	ld	de,(hero_y)
	ld	a,(hero_sprite)
	; fall through

; Makes sprite A, with its top left at world pixel HL, row DE, ready for
; spr_row in the slot IY. Keeps IY.
sprite_ready:
	push	af
	; The screen row: DE - cam_y, from -16 to 239.
	ex	de,hl
	ld	bc,(cam_y)
	or	a
	sbc	hl,bc
	ld	bc,#SP_MAX_ROWS
	add	hl,bc
	ld	a,h
	or	a
	jp	nz,sr_out
	ld	a,l
	sub	#SP_MAX_ROWS
	ld	SP_TOP(iy),a
	ex	de,hl
	; The screen column: (HL - cam_x) / 4.
	ld	bc,(cam_x)
	or	a
	sbc	hl,bc
	jp	c,sr_out		; left of the screen
	ld	a,l
	and	#3
	ld	(spr_shift),a
	srl	h
	rr	l
	srl	h
	rr	l
	ld	a,h
	or	a
	jp	nz,sr_out
	ld	a,l
	cp	#128
	jp	nc,sr_out		; right of the screen
	ld	SP_COL(iy),a
	pop	af
	; The sprite.
	ld	c,a
	ld	a,(spr_shift)
	ld	b,a
	; The same picture at the same shift as last time: the tables stand.
	ld	a,c
	cp	SP_PIC(iy)
	jr	nz,1$
	ld	a,b
	cp	SP_SHIFT(iy)
	jp	z,sr_mark
1$:	ld	a,c
	ld	SP_PIC(iy),a
	ld	SP_SHIFT(iy),b
	ld	a,c
	add	a,a
	ld	hl,#_sprite_table
	add	a,l
	ld	l,a
	jr	nc,2$
	inc	h
2$:	ld	a,(hl)
	inc	hl
	ld	h,(hl)
	ld	l,a
	ld	a,(hl)
	ld	(spr_wb),a
	inc	hl
	ld	a,(hl)
	cp	#SP_MAX_ROWS
	jr	c,3$
	ld	a,#SP_MAX_ROWS
3$:	ld	SP_N(iy),a
	inc	hl
	push	hl
	pop	ix			; the rows: a mask and pixels a byte
	ld	e,SP_TAB(iy)
	ld	d,SP_TAB + 1(iy)
	ld	a,(spr_shift)
	or	a
	jr	nz,sr_shifted
	; Not shifted: keep = NOT mask.
	ld	a,(spr_wb)
	ld	SP_BYTES(iy),a
	ld	c,SP_N(iy)
4$:	push	de
	ld	a,(spr_wb)
	ld	b,a
5$:	ld	a,0(ix)
	cpl
	ld	(de),a
	inc	d
	ld	a,1(ix)
	ld	(de),a
	dec	d
	inc	de
	inc	ix
	inc	ix
	djnz	5$
	pop	de
	call	sr_next_row
	dec	c
	jr	nz,4$
	jp	sr_mark
	; Shifted by s pixels: each byte splits into this byte and the next,
	; with the shift pages.
sr_shifted:
	dec	a
	add	a,a
	ld	c,a
	ld	a,(shift_base + 1)
	add	a,c
	ld	h,a			; the page "left" of the shift
	ld	a,(spr_wb)
	inc	a
	ld	SP_BYTES(iy),a
	ld	a,SP_N(iy)
	ld	(sp_left),a
sr_srow:	push	de
	ld	a,(spr_wb)
	ld	b,a
	ld	c,#0			; the mask carried into the byte
	xor	a
	ld	(sr_cp + 1),a		; the pixels carried
sr_sbyte:	ld	l,0(ix)			; the mask
	ld	a,(hl)
	or	c
	cpl
	ld	(de),a
	inc	h
	ld	c,(hl)
	ld	l,1(ix)			; the pixels
	ld	a,(hl)
	ld	(sr_cn + 1),a
	dec	h
	ld	a,(hl)
sr_cp:	or	#0
	inc	d
	ld	(de),a
	dec	d
sr_cn:	ld	a,#0
	ld	(sr_cp + 1),a
	inc	de
	inc	ix
	inc	ix
	djnz	sr_sbyte
	; The last byte: what was carried.
	ld	a,c
	cpl
	ld	(de),a
	inc	d
	ld	a,(sr_cp + 1)
	ld	(de),a
	pop	de
	call	sr_next_row
	ld	a,(sp_left)
	dec	a
	ld	(sp_left),a
	jr	nz,sr_srow
	; fall through

; Marks the rows of the slot IY in the page of the rows.
sr_mark:
	ld	SP_LIVE(iy),#1
	ld	a,(spr_rows_hi)
	ld	h,a
	ld	l,SP_TOP(iy)
	ld	b,SP_N(iy)
	ld	c,SP_BIT(iy)
1$:	ld	a,(hl)
	or	c
	ld	(hl),a
	inc	l
	djnz	1$
	ret

; DE = the next row of the tables.
sr_next_row:
	ld	a,e
	add	a,#SP_STRIDE
	ld	e,a
	ret	nc
	inc	d
	ret
sr_out:
	pop	af
	ret

; Puts the sprites of the slots in the bits of A over screen row C, as far
; as they are in the light. Keeps C and IX.
spr_row:
	ld	e,a
	ld	a,(cur_hi)
	ld	h,a
	ld	l,c
	ld	a,(hl)			; the span of the light in this row
	add	a,#0x80
	ld	(sw_first + 1),a
	inc	h
	ld	a,(hl)
	add	a,#0x80
	ld	(sw_last + 1),a
	ld	a,e
	ld	iy,#sp_slots
sw_slot:
	srl	a
	jr	nc,sw_next
	push	af
	ld	l,SP_TAB(iy)
	ld	h,SP_TAB + 1(iy)
	; The row of the tables: + (C - top) * SP_STRIDE, within 256.
	ld	a,c
	sub	SP_TOP(iy)
	add	a,a
	add	a,a
	add	a,a
	add	a,l
	ld	l,a
	jr	nc,1$
	inc	h
1$:	ld	a,SP_COL(iy)
	add	a,#0x80
	ld	b,a
	ld	e,SP_BYTES(iy)
sw_byte:
	ld	a,b
sw_first:
	cp	#0
	jr	c,sw_skip		; left of the light
sw_last:
	ld	a,#0
	cp	b
	jr	c,sw_done		; right of it
	in	a,(c)
	and	(hl)			; keep
	inc	h
	or	(hl)			; pixels, a page on
	dec	h
	out	(c),a
sw_skip:
	inc	hl
	inc	b
	jr	z,sw_done		; past the last column of the screen
	dec	e
	jr	nz,sw_byte
sw_done:
	pop	af
sw_next:
	or	a
	ret	z
	ld	de,#SLOT_BYTES
	add	iy,de
	jr	sw_slot
