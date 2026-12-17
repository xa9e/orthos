package org.orthos.proofreader;

import android.content.Context;
import android.os.Build;
import android.text.Editable;
import android.text.NoCopySpan;
import android.text.Spanned;
import android.text.TextPaint;
import android.text.style.CharacterStyle;
import android.util.AttributeSet;
import android.view.MotionEvent;
import android.widget.EditText;

import java.util.function.Consumer;

/** Decorate the existing Editable, never rewrite it or disturb the keyboard's composing spans. */
public final class ProofEditor extends EditText {
    private Consumer<Review.Issue> inspect;
    private float lastY;

    public ProofEditor(Context context, AttributeSet attrs) {
        super(context, attrs);
    }

    void onInspect(Consumer<Review.Issue> listener) {
        inspect = listener;
    }

    void clearMarks() {
        Editable text = getText();
        for (Mark mark : text.getSpans(0, text.length(), Mark.class)) text.removeSpan(mark);
        inspect.accept(null);
    }

    void showMarks(Review review) {
        Editable text = getText();
        if (!review.source.contentEquals(text) || text.length() == 0) return;
        int color = getContext().getColor(R.color.alert);
        for (Review.Issue issue : review.issues) {
            int start = issue.start;
            int end = issue.end;
            if (start == end) {
                // An insertion has no glyph. Anchor the mark but keep the exact edit offset.
                if (start > 0) start = review.source.offsetByCodePoints(start, -1);
                else end = review.source.offsetByCodePoints(end, 1);
            }
            text.setSpan(new Mark(issue, color), start, end, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
        }
        inspectSelection(getSelectionStart(), getSelectionEnd());
    }

    @Override protected void onSelectionChanged(int start, int end) {
        super.onSelectionChanged(start, end);
        if (inspect != null) inspectSelection(start, end);
    }

    private void inspectSelection(int start, int end) {
        Editable text = getText();
        if (start < 0 || end < 0 || Math.max(start, end) > text.length()) return;
        Mark[] marks = text.getSpans(Math.min(start, end), Math.max(start, end), Mark.class);
        inspect.accept(marks.length == 1 ? marks[0].issue : null);
    }

    @Override public boolean onTouchEvent(MotionEvent event) {
        // Let the editor scroll until its edge; don't trap long documents in the parent ScrollView.
        float y = event.getY();
        int action = event.getActionMasked();
        if (action == MotionEvent.ACTION_DOWN || action == MotionEvent.ACTION_MOVE) {
            boolean consume = action == MotionEvent.ACTION_DOWN
                    ? canScrollVertically(-1) || canScrollVertically(1)
                    : canScrollVertically(y < lastY ? 1 : -1);
            getParent().requestDisallowInterceptTouchEvent(consume);
        }
        lastY = y;
        return super.onTouchEvent(event);
    }

    private static final class Mark extends CharacterStyle implements NoCopySpan {
        final Review.Issue issue;
        final int color;

        Mark(Review.Issue issue, int color) {
            this.issue = issue;
            this.color = color;
        }

        @Override public void updateDrawState(TextPaint paint) {
            if (Build.VERSION.SDK_INT >= 29) {
                paint.underlineColor = color;
                paint.underlineThickness = Math.max(2f, paint.density * 2f);
            } else {
                paint.setUnderlineText(true);
                paint.setColor(color);
            }
        }
    }
}
