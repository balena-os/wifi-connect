import React from 'react';
import logo from '../img/logo.svg';
import { Navbar, Provider, Container } from 'rendition';
import { NetworkInfoForm } from './NetworkInfoForm';
import { Notifications } from './Notifications';
import { createGlobalStyle } from 'styled-components';
import { fonts, palette, theme } from '../theme';

const GlobalStyle = createGlobalStyle`
	body {
		margin: 0;
		background: ${palette.warmWhite};
		color: ${palette.plumBlack};
		font-family: ${fonts.body};
		letter-spacing: 0.02em;
		-webkit-font-smoothing: antialiased;
		-moz-osx-font-smoothing: grayscale;
	}

	/* Headings: heavy weight with the brand's orange underline */
	#root h1, #root h2, #root h3 {
		font-family: ${fonts.display};
		font-weight: 800;
		letter-spacing: 0.01em;
		color: ${palette.plumBlack};
		text-decoration: underline;
		text-decoration-color: ${palette.orange};
		text-decoration-thickness: 2px;
		text-underline-offset: 0.2em;
	}

	#root input {
		color: ${palette.plumBlack};
		background: transparent;
	}

	#root button[type='submit']:enabled {
		color: ${palette.warmWhite};
	}

	code {
		font-family: source-code-pro, Menlo, Monaco, Consolas, 'Courier New', monospace;
	}
`;

export interface NetworkInfo {
	ssid?: string;
	identity?: string;
	passphrase?: string;
}

export interface Network {
	ssid: string;
	security: string;
}

const App = () => {
	const [attemptedConnect, setAttemptedConnect] = React.useState(false);
	const [isFetchingNetworks, setIsFetchingNetworks] = React.useState(true);
	const [error, setError] = React.useState('');
	const [availableNetworks, setAvailableNetworks] = React.useState<Network[]>(
		[],
	);

	React.useEffect(() => {
		fetch('/networks')
			.then((data) => {
				if (data.status !== 200) {
					throw new Error(data.statusText);
				}

				return data.json();
			})
			.then(setAvailableNetworks)
			.catch((e: Error) => {
				setError(`Failed to fetch available networks. ${e.message || e}`);
			})
			.finally(() => {
				setIsFetchingNetworks(false);
			});
	}, []);

	const onConnect = (data: NetworkInfo) => {
		setAttemptedConnect(true);
		setError('');

		fetch('/connect', {
			method: 'POST',
			body: JSON.stringify(data),
			headers: {
				'Content-Type': 'application/json',
			},
		})
			.then((resp) => {
				if (resp.status !== 200) {
					throw new Error(resp.statusText);
				}
			})
			.catch((e: Error) => {
				setError(`Failed to connect to the network. ${e.message || e}`);
			});
	};

	return (
		<Provider theme={theme}>
			<GlobalStyle />
			<Navbar brand={<img src={logo} style={{ height: 22 }} alt="balena" />} />

			<Container>
				<Notifications
					attemptedConnect={attemptedConnect}
					hasAvailableNetworks={
						isFetchingNetworks || availableNetworks.length > 0
					}
					error={error}
				/>
				<NetworkInfoForm
					availableNetworks={availableNetworks}
					onSubmit={onConnect}
				/>
			</Container>
		</Provider>
	);
};

export default App;
