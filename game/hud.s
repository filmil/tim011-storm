; SPDX-License-Identifier: Apache-2.0
;
; The status line under the play area: health, depth, stones.

	.module hud
	.hd64
	.include "world.inc"

	.globl	_font
	.globl	hero_hp
	.globl	hero_y
	.globl	stones

	.globl	hud_init
	.globl	hud_update
	.globl	text_at
	.globl	text_at_c
	.globl	help_show
	.globl	screen_clear

HUD_ROW = 242

	.area	_DATA
shown_hp:	.ds	1
shown_depth:	.ds	2
shown_stones:	.ds	1
stones:		.ds	1
digits:		.ds	4

	.area	_CODE

hud_init:
	ld	hl,#labels
	call	text_list
	ld	a,#0xff
	ld	(shown_hp),a
	ld	(shown_stones),a
	ld	(shown_depth + 1),a
	; fall through

hud_update:
	ld	a,(hero_hp)
	ld	hl,#shown_hp
	cp	(hl)
	jr	z,1$
	ld	(hl),a
	; Hearts as stars: the health and blanks up to 8.
	ld	b,a
	ld	de,#digits
	ld	c,#8
	ld	hl,#hp_text
2$:	ld	a,b
	or	a
	ld	a,#'*'
	jr	nz,3$
	ld	a,#' '
	jr	4$
3$:	dec	b
4$:	ld	(hl),a
	inc	hl
	dec	c
	jr	nz,2$
	ld	(hl),#0
	ld	hl,#hp_text
	ld	d,#6
	call	text_at
1$:	; The height above the bottom, in tiles.
	ld	hl,(hero_y)
	srl	h
	rr	l
	srl	h
	rr	l
	srl	h
	rr	l
	ex	de,hl
	ld	hl,#WORLD_H - 1
	or	a
	sbc	hl,de
	ld	de,(shown_depth)
	or	a
	sbc	hl,de
	add	hl,de
	jr	z,5$
	ld	(shown_depth),hl
	call	number
	ld	hl,#digits
	ld	d,#38
	call	text_at
5$:	ld	a,(stones)
	ld	hl,#shown_stones
	cp	(hl)
	ret	z
	ld	(hl),a
	ld	l,a
	ld	h,#0
	call	number
	ld	hl,#digits + 1
	ld	d,#70
	jp	text_at

; Writes HL as three digits, with a 0 byte after them, at digits.
number:
	ld	de,#digits
	ld	bc,#100
	call	1$
	ld	bc,#10
	call	1$
	ld	a,l
	add	a,#'0'
	ld	(de),a
	inc	de
	xor	a
	ld	(de),a
	ret
1$:	ld	a,#'0' - 1
2$:	inc	a
	or	a
	sbc	hl,bc
	jr	nc,2$
	add	hl,bc
	ld	(de),a
	inc	de
	ret

; Writes the texts of a list: column, then the text with a 0 byte, up to
; a column FFh.
text_list:
	ld	a,(hl)
	cp	#0xff
	ret	z
	ld	d,a
	inc	hl
	call	text_at
	jr	text_list

; Writes the text at HL, up to a 0 byte, from byte column D of the status
; line. On return HL is past the 0 byte.
text_at:
	ld	c,#HUD_ROW
	; fall through

; The same from screen row C.
text_at_c:
	ld	a,c
	ld	(ta_row + 1),a
ta_next:
	ld	a,(hl)
	inc	hl
	or	a
	ret	z
	push	hl
	sub	#' '
	jr	c,1$
	cp	#'Z' - ' ' + 1
	jr	c,2$
1$:	xor	a			; a space for anything the font lacks
2$:	ld	l,a
	ld	h,#0
	add	hl,hl
	add	hl,hl
	add	hl,hl
	add	hl,hl
	ld	bc,#_font
	add	hl,bc
ta_row:	ld	c,#0
	ld	e,#8
3$:	ld	a,d
	add	a,#0x80
	ld	b,a
	ld	a,(hl)
	out	(c),a			; the left byte in column D
	inc	hl
	inc	b
	ld	a,(hl)
	out	(c),a			; the right byte in column D + 1
	inc	hl
	inc	c
	dec	e
	jr	nz,3$
	pop	hl
	inc	d
	inc	d
	jr	ta_next

; Shows what the game is about and its keys on a clear screen, and waits
; for a key.
help_show:
	call	screen_clear
	ld	hl,#help_text
1$:	ld	a,(hl)
	cp	#0xff
	jr	z,2$
	ld	c,a			; the row
	inc	hl
	ld	d,(hl)			; the column
	inc	hl
	call	text_at_c
	jr	1$
2$:	; Keys pressed before, and their repeats, do not count.
	ld	b,#20
3$:	push	bc
	call	help_key
	pop	bc
	djnz	3$
4$:	call	help_key
	or	a
	jr	z,4$
	jp	screen_clear

; A key from the keyboard, or 0.
help_key:
	ld	c,#6
	ld	e,#0xff
	jp	5

HCOL = 2			; the left column of the help
KC = 40				; the column of what the keys do
help_text:
	.db	8, 59
	.ascii	"OLUJA"
	.db	0
	.db	18, 55
	.ascii	"THE STORM"
	.db	0
	.db	40, HCOL
	.ascii	"A THUNDERSTORM RAGES OVER THE RUINS ON TOP OF THE WORLD."
	.db	0
	.db	52, HCOL
	.ascii	"YOU START AT THE BOTTOM OF A DEEP, DARK WORLD, WITH ONLY"
	.db	0
	.db	62, HCOL
	.ascii	"A TORCH. CLIMB ALL THE WAY UP."
	.db	0
	.db	80, HCOL
	.ascii	"ON THE WAY, FIND THE TWELVE THUNDER STONES. WITH ALL"
	.db	0
	.db	90, HCOL
	.ascii	"TWELVE, THE GATE TO THE ALTAR ON TOP OPENS."
	.db	0
	.db	108, HCOL
	.ascii	"LIGHTNING SHOWS THE WHOLE WORLD FOR A MOMENT. LOOK WELL:"
	.db	0
	.db	118, HCOL
	.ascii	"THEN THE DARK COMES BACK."
	.db	0
	.db	140, HCOL
	.ascii	"ARROWS OR W A S D"
	.db	0
	.db	140, KC
	.ascii	"WALK, AND CLIMB LADDERS"
	.db	0
	.db	152, HCOL
	.ascii	"SPACE"
	.db	0
	.db	152, KC
	.ascii	"JUMP"
	.db	0
	.db	164, HCOL
	.ascii	"F, M OR RETURN"
	.db	0
	.db	164, KC
	.ascii	"STRIKE"
	.db	0
	.db	176, HCOL
	.ascii	"B"
	.db	0
	.db	176, KC
	.ascii	"BACK WALL ON OR OFF"
	.db	0
	.db	188, HCOL
	.ascii	"H"
	.db	0
	.db	188, KC
	.ascii	"THIS HELP"
	.db	0
	.db	200, HCOL
	.ascii	"ESC"
	.db	0
	.db	200, KC
	.ascii	"QUIT"
	.db	0
	.db	224, 45
	.ascii	"PRESS A KEY TO PLAY"
	.db	0
	.db	248, HCOL
	.include "version.inc"
	.db	0
	.db	0xff

hp_text:	.ds	9

labels:
	.db	0
	.ascii	"HP"
	.db	0
	.db	26
	.ascii	"HEIGHT"
	.db	0
	.db	58
	.ascii	"STONES"
	.db	0
	.db	78
	.ascii	"/12"
	.db	0
	.db	100
	.ascii	"OLUJA"
	.db	0
	.db	0xff
