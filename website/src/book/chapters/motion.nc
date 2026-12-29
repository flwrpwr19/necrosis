surface Chapter {
    Heading("Motion", level: 1)
    Paragraph("Animate a change with a few properties. The compiler writes the animation code.")

    Heading("Springs, reveals and moves")
    Paragraph("Press the button. The handle springs to the side, and the names come in one after the other.")
    Link("motion.nc", href: "#web-motion")
    List {
        Text("`transition` fades changes of color and opacity over the given time.")
        Text("`motion_spring` moves a widget by `motion_distance` while `motion_target` is true. `motion_frequency` sets how fast it swings, and a lower `motion_damping` lets it swing longer.")
        Text("`motion_keyframes` plays an entrance when the widget appears.")
        Text("`motion_sequence` with `motion_stagger` starts the entrances of the children one by one.")
        Text("`motion_layout` slides widgets to their new place when others come or go.")
    }

    Heading("Durations are tokens")
    Paragraph("Declare the times as tokens of type `duration` and the distance as a `length`. You can then tune the motion of a whole program in one place.")

    Heading("Reduced motion")
    Paragraph("Some people ask their system for less motion. The compiled page respects that setting and shows the end state at once. You write no code for it.")
}
