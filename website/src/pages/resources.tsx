// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import type {ReactNode} from 'react';
import clsx from 'clsx';
import Link from '@docusaurus/Link';
import useBaseUrl from '@docusaurus/useBaseUrl';
import Layout from '@theme/Layout';
import Heading from '@theme/Heading';
import Reveal from '@site/src/components/Reveal';
import {DEMO_URL, REPO} from '@site/src/data/product';
import styles from './subpage.module.css';

type Asset = {
  title: string;
  meta: string;
  blurb: string;
  thumb?: string;
  files: {label: string; href: string}[];
};

const ASSETS: Asset[] = [
  {
    title: 'Install and tutorial',
    meta: 'Markdown',
    blurb: 'Install Machina, create your first VM and open a console, in the repository docs.',
    files: [
      {label: 'Install guide', href: `${REPO}/blob/main/docs/install.md`},
      {label: 'Tutorial', href: `${REPO}/blob/main/docs/tutorial.md`},
    ],
  },
  {
    title: 'Subscription model',
    meta: 'Markdown',
    blurb: 'Plans, support levels and terms for production use. A 30-day trial is available on request under the Zyvor Production Licence v2.0.',
    files: [{label: 'Read on GitHub', href: `${REPO}/blob/main/legal/LICENSING-MODEL.md`}],
  },
  {
    title: 'Social card',
    meta: 'JPEG · 1600x900',
    blurb: 'For LinkedIn and X: install, run, console, fleet and operate in five steps.',
    thumb: '/machina-social-card.jpg',
    files: [{label: 'Download JPEG', href: 'pathname:///machina-social-card.jpg'}],
  },
  {
    title: 'Share card',
    meta: 'JPEG · 1200x630',
    blurb: 'The README hero and Open Graph preview, with a dashboard screen showing sample data.',
    thumb: '/machina-share-card.jpg',
    files: [{label: 'Download JPEG', href: 'pathname:///machina-share-card.jpg'}],
  },
];

function Thumb({src, alt}: {src: string; alt: string}) {
  return <img src={useBaseUrl(src)} alt={alt} className={styles.assetThumb} loading="lazy" />;
}

export default function Resources(): ReactNode {
  return (
    <Layout title="Resources" description="Machina guides and brand assets to download.">
      <header className={styles.header}>
        <div className="container">
          <div className="mx-eyebrow">Resources</div>
          <Heading as="h1" className={styles.title}>
            Guides and <span className="mx-gradient">downloads.</span>
          </Heading>
          <p className={styles.lede}>Printable guides for evaluators and operators, plus the cards for sharing Machina.</p>
        </div>
      </header>
      <main className="container mx-section">
        <div className={styles.assetGrid}>
          {ASSETS.map((a, i) => (
            <Reveal key={a.title} delay={(i % 2) * 80}>
              <div className={clsx('mx-card', styles.asset)}>
                {a.thumb && <Thumb src={a.thumb} alt={a.title} />}
                <div className={styles.assetMeta}>{a.meta}</div>
                <Heading as="h3">{a.title}</Heading>
                <p>{a.blurb}</p>
                <div className={styles.assetLinks}>
                  {a.files.map((f) => (
                    <Link key={f.href} className="mx-btn mx-btn--primary" href={f.href}>
                      {f.label}
                    </Link>
                  ))}
                </div>
              </div>
            </Reveal>
          ))}
        </div>
        <Reveal className="text--center">
          <p className="mx-lede mx-center" style={{marginTop: '4rem'}}>
            Want a walkthrough on your own hardware?
          </p>
          <Link className="mx-btn mx-btn--primary" href={DEMO_URL}>
            Book a demo
          </Link>
        </Reveal>
      </main>
    </Layout>
  );
}
