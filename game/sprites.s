; SPDX-License-Identifier: Apache-2.0
;
; Puts sprites on the screen over the light.
;
; A sprite is a width in bytes, a height in rows, and for each byte a mask
; and the pixels: the screen byte becomes (byte AND NOT mask) OR pixels.
; Sprites may stand at any pixel: shift tables move a byte by one, two or
; three pixels, into the byte and the next one.
;
; Before the light is drawn, sprite_ready shifts the sprite into two small
; tables: sp_keep, the bits of the screen to keep (the sprite drawn over
; FFh), and sp_pix, its pixels (drawn over 00h). Right after each row of
; the light, spr_row reads the bytes of the sprite's row back from the
; video memory and writes (byte AND keep) OR pixels: the sprite is off the
; screen only while its row is drawn.

	.module sprites
	.hd64

	.globl	_sprite_table
	.globl	cam_x
	.globl	cam_y
	.globl	draw_sprites_hook
	.globl	hero_x
	.globl	hero_y
	.globl	hero_sprite
	.globl	actors_draw

	.globl	sprites_init
	.globl	sprite_ready
	.globl	spr_row
	.globl	sp_top
	.globl	sp_rows

SP_STRIDE = 8			; bytes in a row of the tables
SP_MAX_ROWS = 32

	.area	_DATA
shift_base:	.ds	2		; the shift tables, on a page boundary
spr_wb:		.ds	1
spr_shift:	.ds	1
sp_top:		.ds	1		; the screen row of the top of the sprite
sp_rows:	.ds	1		; its rows, 0 when there is none
sp_col:		.ds	1		; the screen column of its first byte
sp_bytes:	.ds	1		; bytes in a row
sp_n:		.ds	1
sp_left:	.ds	1
sp_key:		.ds	2		; the picture and shift in the tables

	.area	_BUFFERS
; For a shift of s pixels (1 .. 3): a page with (b << 2s) & FFh, and a page
; with b >> (8 - 2s).
shift_ram:	.ds	6 * 256 + 256
; sp_keep, then sp_pix 256 bytes on.
sp_keep:	.ds	2 * SP_STRIDE * SP_MAX_ROWS
sp_pix = sp_keep + SP_STRIDE * SP_MAX_ROWS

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
	ld	hl,#ready_all
	ld	(draw_sprites_hook),hl
	ret

; Makes the hero ready to be drawn. Only one sprite for now.
ready_all:
	call	actors_draw
	ld	hl,(hero_x)
	ld	de,(hero_y)
	ld	a,(hero_sprite)
	; fall through

; Makes sprite A, with its top left at world pixel HL, row DE, ready for
; spr_row; sp_rows is 0 when it is not on the screen.
sprite_ready:
	push	af
	xor	a
	ld	(sp_rows),a
	; The screen row: DE - cam_y, from -32 to 223.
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
	ld	(sp_top),a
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
	cp	#128 - SP_STRIDE
	jp	nc,sr_out		; at the right edge: not drawn
	ld	(sp_col),a
	pop	af
	; The sprite.
	ld	c,a
	ld	a,(spr_shift)
	ld	b,a
	; The same picture at the same shift as last time: the tables stand.
	ld	hl,#sp_key
	ld	a,c
	cp	(hl)
	jr	nz,1$
	inc	hl
	ld	a,b
	cp	(hl)
	jr	nz,1$
	ld	a,(sp_n)
	ld	(sp_rows),a
	ret
1$:	ld	a,c
	ld	(sp_key),a
	ld	a,b
	ld	(sp_key + 1),a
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
3$:	ld	(sp_n),a
	inc	hl
	push	hl
	pop	ix			; the rows: a mask and pixels a byte
	ld	de,#sp_keep
	ld	a,(spr_shift)
	or	a
	jr	nz,sr_shifted
	; Not shifted: keep = NOT mask.
	ld	a,(spr_wb)
	ld	(sp_bytes),a
	ld	a,(sp_n)
	ld	c,a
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
	ld	a,(sp_n)
	ld	(sp_rows),a
	ret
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
	ld	(sp_bytes),a
	ld	a,(sp_n)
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
	ld	a,(sp_n)
	ld	(sp_rows),a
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

; Puts row A of the ready sprite over screen row C. Keeps C.
spr_row:
	add	a,a
	add	a,a
	add	a,a			; * SP_STRIDE
	ld	hl,#sp_keep
	add	a,l
	ld	l,a
	jr	nc,1$
	inc	h
1$:	ld	a,(sp_col)
	add	a,#0x80
	ld	b,a
	ld	a,(sp_bytes)
	ld	e,a
2$:	in	a,(c)
	and	(hl)			; keep
	inc	h
	or	(hl)			; pixels, a page on
	dec	h
	out	(c),a
	inc	hl
	inc	b
	dec	e
	jr	nz,2$
	ret
