// A plain window standing in for the app being presented. The checks make
// sure the overlay never takes its focus.
import Gtk from 'gi://Gtk?version=4.0';

const app = new Gtk.Application({application_id: 'org.example.Presented'});

app.connect('activate', () => {
    const window = new Gtk.ApplicationWindow({
        application: app, title: 'Presented', default_width: 900, default_height: 600,
    });
    window.present();
});

app.run([]);
