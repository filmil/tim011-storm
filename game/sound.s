; SPDX-License-Identifier: Apache-2.0
;
; Sounds on the AY sound card: FCh selects a register, F4h writes it.

	.module sound
	.hd64

	.globl	sound_init
	.globl	sound_thunder
	.globl	sound_stone
	.globl	sound_strike
	.globl	sound_squeak
	.globl	sound_ouch

AY_SEL = 0xfc
AY_DATA = 0xf4

	.area	_CODE

; Writes E to AY register A.
ay_write:
	out	(AY_SEL),a
	ld	a,e
	out	(AY_DATA),a
	ret

; Writes the register, value pairs at HL, up to a register FFh.
ay_list:
	ld	a,(hl)
	cp	#0xff
	ret	z
	inc	hl
	ld	e,(hl)
	inc	hl
	call	ay_write
	jr	ay_list

sound_init:
	ld	hl,#quiet
	jr	ay_list

; A long rumble of noise that fades.
sound_thunder:
	ld	hl,#thunder
	jr	ay_list

; A clear tone that fades: a stone is taken.
sound_stone:
	ld	hl,#chime
	jr	ay_list

; The knife goes through the air.
sound_strike:
	ld	hl,#swish
	jr	ay_list

; An enemy is hit.
sound_squeak:
	ld	hl,#squeak
	jr	ay_list

; The hero is hurt.
sound_ouch:
	ld	hl,#ouch
	jr	ay_list

quiet:
	.db	7,0x3f, 8,0, 9,0, 10,0, 0xff
swish:
	.db	6,4, 7,0x37, 8,0x10, 11,0, 12,2, 13,0, 0xff
squeak:
	.db	0,0x28, 1,0, 7,0x3e, 8,0x10, 11,0, 12,5, 13,0, 0xff
ouch:
	.db	0,0x40, 1,2, 7,0x3e, 8,0x10, 11,0, 12,8, 13,0, 0xff
chime:
	.db	0,0x50, 1,0, 7,0x3e, 8,0x10, 11,0, 12,0x10, 13,0, 0xff
thunder:
	.db	6,31, 7,0x37, 8,0x10, 11,0, 12,0x40, 13,0, 0xff
