// balena brand palette, applied on top of rendition's default theme.
import type { ThemeType } from 'rendition';

// rendition's Provider deep-merges its theme prop over the default theme, but
// types it as Partial<Theme>, which needs every nested object in full. Typing
// the overrides as a deep partial still checks the keys and value types.
type DeepPartial<T> = {
	[K in keyof T]?: T[K] extends object ? DeepPartial<T[K]> : T[K];
};

export const palette = {
	warmWhite: '#fbf4ee',
	mushroom: '#e9dcd3',
	astralBlue: '#042733',
	oliveGreen: '#4e5814',
	plumBlack: '#27212a',
	palePink: '#ffcbe3',
	paleYellow: '#ffffbc',
	paleOrange: '#ffae8b',
	paleBlue: '#c8daff',
	orange: '#ff6e30',
	// Brand linework: plum black at 50% over warm white, as a solid colour
	// so it also works where rendition expects a hex value
	line: '#918a8c',
};

// System fonts only: the portal stays small, with nothing extra to download
// over the device's access point.
const systemFonts =
	"-apple-system, BlinkMacSystemFont, 'Segoe UI', 'Roboto', 'Oxygen', 'Ubuntu', 'Cantarell', 'Fira Sans', 'Droid Sans', 'Helvetica Neue', sans-serif";

export const fonts = {
	display: systemFonts,
	body: systemFonts,
};

const overrides: DeepPartial<ThemeType> = {
	font: fonts.body,
	colors: {
		primary: {
			main: palette.plumBlack,
			semilight: palette.mushroom,
			light: palette.astralBlue,
			dark: palette.astralBlue,
		},
		secondary: {
			main: palette.plumBlack,
			semilight: palette.line,
			light: palette.plumBlack,
			dark: palette.plumBlack,
		},
		tertiary: {
			main: palette.astralBlue,
			semilight: palette.paleBlue,
			light: palette.astralBlue,
			dark: palette.astralBlue,
		},
		quartenary: {
			main: palette.mushroom,
			light: palette.warmWhite,
			dark: palette.line,
		},
		text: {
			main: palette.plumBlack,
			light: palette.plumBlack,
			dark: palette.plumBlack,
		},
		info: {
			main: palette.astralBlue,
			semilight: palette.paleBlue,
			light: palette.paleBlue,
			dark: palette.plumBlack,
		},
		warning: {
			main: palette.oliveGreen,
			semilight: palette.paleYellow,
			light: palette.paleYellow,
			dark: palette.plumBlack,
		},
		danger: {
			main: palette.plumBlack,
			semilight: palette.paleOrange,
			light: palette.paleOrange,
			dark: palette.plumBlack,
		},
		// Only rendition's Navbar uses gray.dark, as its background
		gray: {
			main: palette.mushroom,
			light: palette.warmWhite,
			dark: palette.plumBlack,
		},
		success: {
			main: palette.oliveGreen,
			semilight: palette.mushroom,
			light: palette.mushroom,
			dark: palette.plumBlack,
		},
	},
	global: {
		font: {
			family: fonts.body,
		},
		control: {
			border: {
				color: palette.line,
			},
		},
		colors: {
			focus: palette.astralBlue,
			placeholder: palette.line,
		},
		selected: {
			background: palette.plumBlack,
		},
		hover: {
			background: {
				color: palette.mushroom,
			},
		},
		active: {
			background: {
				color: palette.mushroom,
			},
		},
		drop: {
			extend: `
				color: ${palette.plumBlack};
				background: ${palette.warmWhite};
				border: 1px solid ${palette.line};
				animation-duration: 0s;
			`,
		},
	},
	button: {
		border: {
			color: palette.plumBlack,
		},
	},
	select: {
		icons: {
			color: palette.plumBlack,
		},
		control: {
			extend: `color: ${palette.plumBlack}`,
		},
	},
};

export const theme = overrides as Partial<ThemeType>;
