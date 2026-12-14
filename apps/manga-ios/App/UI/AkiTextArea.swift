import SwiftUI

/// A glass box for text that runs over many lines: a pasted definition (monospaced), or words of your own (`prose`).
struct AkiTextArea: View {
    @Binding var text: String
    var height: CGFloat = 160
    var prose = false
    /// The name VoiceOver reads for the box.
    var label = ""
    /// Grey words shown while the box is empty.
    var placeholder = ""

    var body: some View {
        TextEditor(text: $text)
            .font(prose ? .system(.body, design: .rounded) : .system(.footnote, design: .monospaced))
            .foregroundStyle(Aki.text)
            .scrollContentBackground(.hidden)
            .autocorrectionDisabled(!prose)
            .textInputAutocapitalization(prose ? .sentences : .never)
            // A fixed height: a long paste scrolls inside the box instead of pushing the buttons below it off the screen.
            .frame(height: height)
            .accessibilityLabel(label)
            .padding(10)
            .overlay(alignment: .topLeading) {
                if text.isEmpty && !placeholder.isEmpty {
                    AkiText(placeholder, .body, tone: .muted).padding(.horizontal, 15).padding(.top, 18).allowsHitTesting(false)
                }
            }
            .akiGlass(.rounded(18), interactive: false)
    }
}
