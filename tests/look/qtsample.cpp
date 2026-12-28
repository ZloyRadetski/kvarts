// A plain Qt Widgets window with the common controls, to see the Kvarts widget style and window frame.
#include <QtWidgets>
int main(int argc, char **argv) {
    QApplication app(argc, argv);
    QWidget w;
    w.setWindowTitle(argc > 1 ? argv[1] : "Qt sample");
    auto *v = new QVBoxLayout(&w);
    auto *tabs = new QTabWidget;
    auto *page = new QWidget;
    auto *f = new QFormLayout(page);
    auto *edit = new QLineEdit("Some text");
    auto *combo = new QComboBox;
    combo->addItems({"First", "Second"});
    auto *spin = new QSpinBox;
    spin->setValue(42);
    auto *check = new QCheckBox("Checked");
    check->setChecked(true);
    auto *radio = new QRadioButton("Chosen");
    radio->setChecked(true);
    auto *slider = new QSlider(Qt::Horizontal);
    slider->setValue(40);
    auto *bar = new QProgressBar;
    bar->setValue(65);
    f->addRow("Field", edit);
    f->addRow("List", combo);
    f->addRow("Number", spin);
    f->addRow(check, radio);
    f->addRow("Slider", slider);
    f->addRow("Progress", bar);
    auto *list = new QListWidget;
    list->addItems({"Row one", "Row two", "Row three"});
    list->setCurrentRow(1);
    f->addRow(list);
    tabs->addTab(page, "Controls");
    tabs->addTab(new QWidget, "Other");
    v->addWidget(tabs);
    auto *box = new QDialogButtonBox(QDialogButtonBox::Ok | QDialogButtonBox::Cancel);
    v->addWidget(box);
    w.resize(520, 520);
    w.show();
    edit->clearFocus();
    box->button(QDialogButtonBox::Ok)->setFocus();
    return app.exec();
}
