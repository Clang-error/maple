import { site } from '@/lib/data/links';
import { RELEASES_PAGE } from '@/lib/releases';
import { seo } from '@/lib/seo';
import { Landing } from '@/components/landing/Landing';
import { planFor } from '@/lib/releases-hook';
import { detect } from '@/lib/releases';
import { createFileRoute } from '@tanstack/react-router';
import { createServerFn } from '@tanstack/react-start';
import { getRequestHeader } from '@tanstack/react-start/server';

/** The visitor's system from their request, so the server renders the download button in its final shape. */
const serverVisitor = createServerFn({ method: 'GET' }).handler(() => {
	const platform = (getRequestHeader('sec-ch-ua-platform') ?? '').replaceAll('"', '');
	return detect(getRequestHeader('user-agent') ?? '', platform ? { platform } : {});
});

export const Route = createFileRoute('/')({
	// The static site has no request to read, so it starts from the plain download link.
	loader: () => (import.meta.env.VITE_STATIC === '1' ? undefined : serverVisitor()),
	component: Home,
	head: () => {
		const page = seo({
			title: 'Maple: YouTube Music and your files, together',
			description:
				'Maple is a free, native desktop client for YouTube Music and the music on your disk, for Windows, macOS and Linux. Synced lyrics, gapless playback, themes and Sessions.',
			path: '/'
		});
		return { ...page, scripts: [{ type: 'application/ld+json', children: JSON.stringify(software) }] };
	}
});

/** What search engines show as the app's card: a free desktop app with its downloads. */
const software = {
	'@context': 'https://schema.org',
	'@type': 'SoftwareApplication',
	name: 'Maple',
	description: 'A native desktop client for YouTube Music and your local files.',
	applicationCategory: 'MultimediaApplication',
	operatingSystem: 'Windows, macOS, Linux',
	url: site,
	downloadUrl: `${RELEASES_PAGE}/latest`,
	license: 'https://www.gnu.org/licenses/gpl-3.0.html',
	isAccessibleForFree: true,
	offers: { '@type': 'Offer', price: '0', priceCurrency: 'USD' }
};

function Home() {
	const visitor = Route.useLoaderData();
	return <Landing initial={visitor ? planFor(visitor) : undefined} />;
}
