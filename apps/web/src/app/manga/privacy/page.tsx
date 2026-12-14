import type { Metadata } from "next";

import { Page, Section } from "@/components/prose";
import { REPO_URL } from "@/constants/site";

export const metadata: Metadata = {
  title: "Privacy policy | Akidev for iPhone and Android",
  description: "What the Akidev reader for iPhone and Android sends about how it is used, what it never sends, and how to turn it off.",
};

const link = "text-ink underline decoration-ink/30 underline-offset-4 transition-colors hover:decoration-ink";

export default function MangaPrivacyPage() {
  return (
    <Page
      title="Privacy."
      lead="The Akidev app for iPhone and Android has no accounts and no advertising, and it does not track you. It sends anonymous usage reports, so we can fix crashes and improve the app. You can turn them off in Settings. This is all of it."
    >
      <Section title="What we collect">
        <p>
          The app sends anonymous reports about how it is used, to PostHog (US cloud), a service we use to read them. A report says that
          something happened: the app opened, a screen was shown, a chapter was started or finished, a source was added, a download
          finished, or an error appeared. It carries counts, kinds, on or off values and timings. Each report also carries the app
          version, your phone&apos;s system version and device type, and your time zone.
        </p>
        <p>
          An install is a random number made at the first start and kept on your phone. It is not linked to a name, an email, an account
          or your phone&apos;s advertising identifier. The app asks PostHog not to work out a place from your connection.
        </p>
      </Section>

      <Section title="What we never send">
        <p>
          The reports never include what you search for, the titles you read, the names or addresses of your sources, file names, links,
          notes or anything you typed. We run no server for the app that holds your library or your reading.
        </p>
      </Section>

      <Section title="Turning it off">
        <p>
          Settings has a switch named &ldquo;Share usage reports&rdquo;. It is on by default. When you turn it off, the app
          sends no reports, and it works exactly the same.
        </p>
        <p>
          With the switch off, the app still asks PostHog whether there is news to show about a new version. That request carries the
          random install number, the app version, your system version, device type and time zone. It sends no reports.
        </p>
      </Section>

      <Section title="What stays on your phone">
        <p>
          Your library, categories, reading progress, settings, downloaded chapters and the sources you installed are kept on your own
          device, in the app&apos;s storage. A backup is a file you create and keep wherever you choose; the app never uploads it.
          Books you add and the voice you download for reading aloud stay there too. Deleting the app deletes all of it.
        </p>
      </Section>

      <Section title="Sources and repositories">
        <p>
          To show you anything, the app contacts the sites that the sources you installed describe, and the repositories you added to
          get those sources (a GitHub address, for example). Like any website they see your connection&apos;s address and what you
          asked for, under their own privacy policies. We do not operate them and do not see those requests.
        </p>
        <p>
          Reading aloud downloads a voice file once from a public repository on GitHub; after that it runs on your phone and nothing you
          read leaves it. Books come from files you pick or catalogues you add, and the app contacts only those addresses.
        </p>
        <p>The app adds no repository and no source by itself. Only add ones you trust.</p>
      </Section>

      <Section title="Short questions">
        <p>
          Now and then the app may ask one short question, such as how you like reading in Akidev. You answer by tapping a face or a
          choice, and you can skip it or close it. Your answers are sent to PostHog with the same random install number. They carry no
          name, no email and no account. The questions never ask you to type anything. With the &ldquo;Share usage reports&rdquo;
          switch off, the app asks none.
        </p>
      </Section>

      <Section title="Crash reports">
        <p>
          On Android, when the switch is on, a crash report is sent to PostHog. It holds the type of error and where in the
          code it happened. It never holds the error message, because a message could
          name a source or a file. The iPhone app sends no crash reports of its own yet.
        </p>
        <p>
          If you chose to share diagnostics with developers in your phone&apos;s settings (Apple on iPhone, Google on Android), the
          platform may also pass us an anonymous crash report under its own terms.
        </p>
      </Section>

      <Section title="Children">
        <p>
          The app does not knowingly collect information about anyone&apos;s identity. Because it reads whatever sources you add, some of what you can
          open may be for adults; sources marked 18+ stay hidden until you turn them on in Settings.
        </p>
      </Section>

      <Section title="Contact">
        <p>
          Akidev is open source. Questions or concerns can be raised as an issue at{" "}
          <a href={REPO_URL} className={link} rel="noopener">
            the repository
          </a>
          .
        </p>
      </Section>
    </Page>
  );
}
