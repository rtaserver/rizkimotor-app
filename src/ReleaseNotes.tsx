import type { ReactNode } from "react";

const INLINE_TOKEN = /(`[^`]+`|\*\*[^*]+\*\*)/g;

function renderInline(text: string): ReactNode[] {
  return text.split(INLINE_TOKEN).map((part, index) => {
    if (part.startsWith("`") && part.endsWith("`")) {
      return <code key={index}>{part.slice(1, -1)}</code>;
    }
    if (part.startsWith("**") && part.endsWith("**")) {
      return <strong key={index}>{part.slice(2, -2)}</strong>;
    }
    return part;
  });
}

/** Catatan rilis GitHub (Markdown ringkas) sebagai daftar judul dan butir. */
export default function ReleaseNotes({ body }: { body: string }) {
  const blocks: ReactNode[] = [];
  let list: string[] = [];

  const flushList = () => {
    if (list.length === 0) return;
    blocks.push(
      <ul key={`list-${blocks.length}`}>
        {list.map((item, index) => (
          <li key={index}>{renderInline(item)}</li>
        ))}
      </ul>,
    );
    list = [];
  };

  body.split(/\r?\n/).forEach((raw, index) => {
    const line = raw.trim();
    if (!line) {
      flushList();
      return;
    }

    const heading = line.match(/^#{2,4}\s+(.+)$/);
    if (heading) {
      flushList();
      blocks.push(<h4 key={`heading-${index}`}>{renderInline(heading[1])}</h4>);
      return;
    }

    if (/^[-*]\s+/.test(line)) {
      list.push(line.replace(/^[-*]\s+/, ""));
      return;
    }

    flushList();
    blocks.push(<p key={`paragraph-${index}`}>{renderInline(line)}</p>);
  });

  flushList();

  return <>{blocks}</>;
}
